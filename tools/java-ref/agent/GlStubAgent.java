import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.MethodModel;
import java.lang.classfile.MethodTransform;
import java.lang.classfile.Opcode;
import java.lang.classfile.TypeKind;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.nio.ByteBuffer;
import java.security.ProtectionDomain;
import java.util.List;

/**
 * A Java agent that lets the game's renderers run with no OpenGL context, for the WP17 references (ModelRef and the
 * others that draw). As the game's client classes load, it rewrites them in memory:
 *
 * - every call to a static method of org.lwjgl.opengl or org.lwjgl.glfw does nothing: its arguments are dropped and
 *   it returns zero, false or null. The renderers' own state (RenderSystem's matrices, colour and switches) is plain
 *   Java and still works.
 * - Mesh.upload, Mesh.draw and RenderSystem.draw first call {@link Sink}'s methods, so a reference sees each mesh as it
 *   is built and each draw with the state current then. RenderSystem.draw and drawVertexArray then return: with no
 *   shader programs they would fail. Textures.getTexture(BufferedImage) returns 0 at once.
 *
 * Nothing under the Java project changes.
 *
 *   JDK="C:/Program Files/Java/jdk-25/bin"
 *   "$JDK/javac" -d target/glstub/agent tools/java-ref/agent/GlStubAgent.java
 *   printf 'Premain-Class: GlStubAgent\n' > target/glstub/manifest.txt
 *   "$JDK/jar" cfm target/glstub/agent.jar target/glstub/manifest.txt -C target/glstub/agent .
 */
public class GlStubAgent {
    static final ClassDesc AGENT = ClassDesc.of("GlStubAgent");

    /** What a reference listens with. */
    public interface Sink {
        void upload(Object mesh, ByteBuffer vertices, int count, int mode, int attributes);

        void drawMesh(Object mesh);

        void draw(int mode, ByteBuffer vertices, int count, int attributes);
    }

    public static Sink sink;

    public static void premain(String args, Instrumentation inst) {
        inst.addTransformer(new ClassFileTransformer() {
            public byte[] transform(Module module, ClassLoader loader, String name, Class<?> cls, ProtectionDomain pd,
                    byte[] bytes) {
                if (name == null || !(name.startsWith("net/minecraft/client/") || name.startsWith("net/minecraft/world/"))) {
                    return null;
                }
                try {
                    return rewrite(name, bytes);
                } catch (Throwable t) {
                    t.printStackTrace();
                    System.exit(3);
                    return null;
                }
            }
        });
    }

    static byte[] rewrite(String name, byte[] bytes) {
        ClassFile cf = ClassFile.of();
        ClassModel model = cf.parse(bytes);
        // One code transform per method: chaining ClassTransforms that each transform method bodies loses all but the
        // last one's changes.
        ClassTransform t = (cb, ce) -> {
            if (ce instanceof MethodModel m && m.code().isPresent()) {
                CodeTransform code = new NoGl();
                if (name.equals("net/minecraft/client/renderer/gpu/Mesh") && is(m, "upload", "(Ljava/nio/ByteBuffer;III)V")) {
                    code = hook("upload", "(Ljava/lang/Object;Ljava/nio/ByteBuffer;III)V", true, "(Ljava/nio/ByteBuffer;III)V", false)
                        .andThen(code);
                } else if (name.equals("net/minecraft/client/renderer/gpu/Mesh") && is(m, "draw", "()V")) {
                    code = hook("drawMesh", "(Ljava/lang/Object;)V", true, "()V", false).andThen(code);
                } else if (name.equals("net/minecraft/client/renderer/gpu/RenderSystem")
                        && is(m, "draw", "(ILjava/nio/ByteBuffer;II)V")) {
                    code = hook("draw", "(ILjava/nio/ByteBuffer;II)V", false, "(ILjava/nio/ByteBuffer;II)V", true)
                        .andThen(code);
                } else if (name.equals("net/minecraft/client/renderer/gpu/RenderSystem")
                        && m.methodName().equalsString("drawVertexArray")) {
                    code = returnAtStart().andThen(code);
                } else if (name.equals("net/minecraft/client/renderer/Textures")
                        && is(m, "getTexture", "(Ljava/awt/image/BufferedImage;)I")) {
                    code = returnZeroAtStart().andThen(code);
                }
                cb.transformMethod(m, MethodTransform.transformingCode(code));
            } else {
                cb.with(ce);
            }
        };
        return cf.transformClass(model, t);
    }

    static boolean is(MethodModel m, String name, String desc) {
        return m.methodName().equalsString(name) && m.methodType().equalsString(desc);
    }

    /** A void method's body made to return at once (what follows is dead, and the class file API patches it). */
    static CodeTransform returnAtStart() {
        return new CodeTransform() {
            public void atStart(CodeBuilder b) {
                b.return_();
            }

            public void accept(CodeBuilder b, CodeElement e) {
                b.with(e);
            }
        };
    }

    /** An int method's body made to return 0 at once: Textures.getTexture, which would upload with no context. */
    static CodeTransform returnZeroAtStart() {
        return new CodeTransform() {
            public void atStart(CodeBuilder b) {
                b.iconst_0();
                b.ireturn();
            }

            public void accept(CodeBuilder b, CodeElement e) {
                b.with(e);
            }
        };
    }

    /**
     * A transform that calls GlStubAgent.on`name`(args) at the start of a void method, passing `this` first if asked,
     * and then returns if `replace`, so that the method's own body never runs.
     */
    static CodeTransform hook(String name, String hookDesc, boolean withThis, String ownDesc, boolean replace) {
        MethodTypeDesc own = MethodTypeDesc.ofDescriptor(ownDesc);
        return new CodeTransform() {
            public void atStart(CodeBuilder b) {
                int slot = 0;
                if (withThis) {
                    b.aload(0);
                    slot = 1;
                }
                for (ClassDesc p : own.parameterList()) {
                    TypeKind k = TypeKind.from(p);
                    b.loadLocal(k, slot);
                    slot += k.slotSize();
                }
                b.invokestatic(AGENT, "on" + Character.toUpperCase(name.charAt(0)) + name.substring(1),
                    MethodTypeDesc.ofDescriptor(hookDesc));
                if (replace) {
                    b.return_();
                }
            }

            public void accept(CodeBuilder b, CodeElement e) {
                b.with(e);
            }
        };
    }

    public static void onUpload(Object mesh, ByteBuffer vertices, int count, int mode, int attributes) {
        if (sink != null) {
            sink.upload(mesh, vertices, count, mode, attributes);
        }
    }

    public static void onDrawMesh(Object mesh) {
        if (sink != null) {
            sink.drawMesh(mesh);
        }
    }

    public static void onDraw(int mode, ByteBuffer vertices, int count, int attributes) {
        if (sink != null) {
            sink.draw(mode, vertices, count, attributes);
        }
    }

    /** Drops every static call into OpenGL or GLFW, leaving the default value of its return type. */
    static class NoGl implements CodeTransform {
        public void accept(CodeBuilder b, CodeElement e) {
            if (e instanceof InvokeInstruction i && i.opcode() == Opcode.INVOKESTATIC) {
                String owner = i.owner().asInternalName();
                if (owner.startsWith("org/lwjgl/opengl/") || owner.startsWith("org/lwjgl/glfw/")) {
                    MethodTypeDesc d = i.typeSymbol();
                    List<ClassDesc> params = d.parameterList();
                    for (int p = params.size() - 1; p >= 0; p--) {
                        if (TypeKind.from(params.get(p)).slotSize() == 2) {
                            b.pop2();
                        } else {
                            b.pop();
                        }
                    }
                    switch (TypeKind.from(d.returnType())) {
                        case VOID -> { }
                        case LONG -> b.lconst_0();
                        case FLOAT -> b.fconst_0();
                        case DOUBLE -> b.dconst_0();
                        case REFERENCE -> b.aconst_null();
                        default -> b.iconst_0();
                    }
                    return;
                }
            }
            b.with(e);
        }
    }
}

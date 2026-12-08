import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.Opcode;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.classfile.instruction.NewObjectInstruction;
import java.lang.classfile.instruction.StackInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.security.ProtectionDomain;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;

/**
 * A Java agent for EntityRef. The compiled game in minecraft/bin predates the exact-run switch (util.Randoms), so its
 * entities draw from the clock: each entity's `new Random()`, and Math.random() for a mob's or an item's starting
 * angles and knockback. As classes load, this rewrites them to draw as util.Randoms does in an exact run:
 *
 * - the one `new Random()` in Entity's constructor becomes `EntityRefAgent.entityRandom(this.entityId)`;
 * - every Math.random() in net.minecraft.world.entity becomes `EntityRefAgent.random()`, one seeded generator. These
 *   are exactly the calls src turned into util.Randoms.random().
 *
 * So the reference data is the same on every run. Nothing under the Java project changes: classes are rewritten in
 * memory as they load.
 *
 * For ParticleRef (WP18) it also rewrites:
 * - every Math.random() in net.minecraft.client.particle, as above: the particles' own draws, which src left on
 *   Math.random() and which an exact run makes reproducible here as Randoms.random() would;
 * - GameRenderer.renderWeather, so that it runs with no GL: its calls to RenderSystem, WorldLight and Textures do
 *   nothing (their arguments popped, a zero or null returned), and Tesselator.end() hands what was built to
 *   EntityRefAgent.captureEnd instead of drawing it, for ParticleRef to read back.
 *
 *   JDK="C:/Program Files/Java/jdk-25/bin"
 *   "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
 *   printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
 *   "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
 */
public class EntityRefAgent {
    static final ClassDesc RANDOM = ClassDesc.of("java.util.Random");
    static final ClassDesc ENTITY = ClassDesc.of("net.minecraft.world.entity.Entity");
    static final ClassDesc AGENT = ClassDesc.of("EntityRefAgent");

    public static void premain(String args, Instrumentation inst) {
        inst.addTransformer(new ClassFileTransformer() {
            public byte[] transform(Module module, ClassLoader loader, String name, Class<?> cls, ProtectionDomain pd,
                    byte[] bytes) {
                if (name == null || !(name.startsWith("net/minecraft/world/entity/")
                        || name.startsWith("net/minecraft/client/particle/")
                        || name.equals("net/minecraft/client/renderer/GameRenderer"))) {
                    return null;
                }
                try {
                    return rewrite(name, bytes);
                } catch (Throwable t) {
                    // A transformer's exception is otherwise dropped, and the class would load unchanged.
                    t.printStackTrace();
                    System.exit(3);
                    return null;
                }
            }
        });
    }

    public static byte[] rewrite(String name, byte[] bytes) {
        ClassFile cf = ClassFile.of();
        ClassModel model = cf.parse(bytes);
        if (name.equals("net/minecraft/client/renderer/GameRenderer")) {
            return cf.transformClass(model, ClassTransform.transformingMethodBodies(
                m -> m.methodName().equalsString("renderWeather"), new NoGl()));
        }
        ClassTransform t = ClassTransform.transformingMethodBodies(new SharedRandom());
        if (name.equals("net/minecraft/world/entity/Entity")) {
            t = t.andThen(ClassTransform.transformingMethodBodies(
                m -> m.methodName().equalsString("<init>"), CodeTransform.ofStateful(SeededRandom::new)));
        }
        return cf.transformClass(model, t);
    }

    /** Replaces `invokestatic Math.random()D` with `invokestatic EntityRefAgent.random()D`. */
    static class SharedRandom implements CodeTransform {
        public void accept(CodeBuilder b, CodeElement e) {
            if (e instanceof InvokeInstruction i && i.opcode() == Opcode.INVOKESTATIC
                    && i.owner().asSymbol().equals(ClassDesc.of("java.lang.Math")) && i.name().equalsString("random")) {
                b.invokestatic(AGENT, "random", MethodTypeDesc.ofDescriptor("()D"));
            } else {
                b.with(e);
            }
        }
    }

    /** Replaces `new Random; dup; invokespecial Random.<init>()V` with `aload_0; getfield entityId; invokestatic entityRandom`. */
    static class SeededRandom implements CodeTransform {
        final List<CodeElement> held = new ArrayList<>();

        public void accept(CodeBuilder b, CodeElement e) {
            if (held.isEmpty()) {
                if (e instanceof NewObjectInstruction n && n.className().asSymbol().equals(RANDOM)) {
                    held.add(e);
                } else {
                    b.with(e);
                }
                return;
            }
            if (held.size() == 1 && e instanceof StackInstruction s && s.opcode() == Opcode.DUP) {
                held.add(e);
                return;
            }
            if (held.size() == 2 && e instanceof InvokeInstruction i && i.opcode() == Opcode.INVOKESPECIAL
                    && i.owner().asSymbol().equals(RANDOM) && i.typeSymbol().equals(MethodTypeDesc.ofDescriptor("()V"))) {
                held.clear();
                b.aload(0);
                b.getfield(ENTITY, "entityId", ConstantDescs.CD_int);
                b.invokestatic(AGENT, "entityRandom", MethodTypeDesc.of(RANDOM, ConstantDescs.CD_int));
                return;
            }
            for (CodeElement h : held) {
                b.with(h);
            }
            held.clear();
            b.with(e);
        }

        public void atEnd(CodeBuilder b) {
            for (CodeElement h : held) {
                b.with(h);
            }
            held.clear();
        }
    }

    static final java.util.Set<ClassDesc> STUBBED = java.util.Set.of(
        ClassDesc.of("net.minecraft.client.renderer.gpu.RenderSystem"),
        ClassDesc.of("net.minecraft.client.renderer.WorldLight"),
        ClassDesc.of("net.minecraft.client.renderer.Textures"));
    static final ClassDesc TESSELATOR = ClassDesc.of("net.minecraft.client.renderer.Tesselator");

    /**
     * In renderWeather: a call to RenderSystem, WorldLight or Textures pops its arguments (and its object) and pushes
     * a zero or null for what it returns; Tesselator.end() becomes captureEnd(t).
     */
    static class NoGl implements CodeTransform {
        public void accept(CodeBuilder b, CodeElement e) {
            if (!(e instanceof InvokeInstruction i)) {
                b.with(e);
                return;
            }
            ClassDesc owner = i.owner().asSymbol();
            if (owner.equals(TESSELATOR) && i.name().equalsString("end")
                    && i.typeSymbol().equals(MethodTypeDesc.ofDescriptor("()V"))) {
                b.invokestatic(AGENT, "captureEnd", MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_Object));
                return;
            }
            if (!STUBBED.contains(owner)) {
                b.with(e);
                return;
            }
            MethodTypeDesc type = i.typeSymbol();
            for (int k = type.parameterCount() - 1; k >= 0; k--) {
                ClassDesc p = type.parameterType(k);
                if (p.equals(ConstantDescs.CD_long) || p.equals(ConstantDescs.CD_double)) {
                    b.pop2();
                } else {
                    b.pop();
                }
            }
            if (i.opcode() != Opcode.INVOKESTATIC) {
                b.pop();
            }
            ClassDesc r = type.returnType();
            if (r.equals(ConstantDescs.CD_void)) {
                return;
            } else if (r.equals(ConstantDescs.CD_long)) {
                b.lconst_0();
            } else if (r.equals(ConstantDescs.CD_double)) {
                b.dconst_0();
            } else if (r.equals(ConstantDescs.CD_float)) {
                b.fconst_0();
            } else if (r.isPrimitive()) {
                b.iconst_0();
            } else {
                b.aconst_null();
            }
        }
    }

    /** What the last Tesselator.end() in renderWeather built, as Java's vertex bytes; empty if nothing. */
    public static byte[] captured = new byte[0];

    /** Tesselator.end() in renderWeather: keeps what was built instead of drawing it. */
    public static void captureEnd(Object tesselator) {
        try {
            Object built = tesselator.getClass().getMethod("endBuilt").invoke(tesselator);
            if (built == null) {
                captured = new byte[0];
                return;
            }
            java.nio.ByteBuffer data = (java.nio.ByteBuffer)built.getClass().getField("data").get(built);
            int count = built.getClass().getField("vertexCount").getInt(built);
            byte[] bytes = new byte[count * 32];
            data.get(0, bytes);
            captured = bytes;
            built.getClass().getMethod("free").invoke(built);
        } catch (ReflectiveOperationException ex) {
            throw new RuntimeException(ex);
        }
    }

    static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    static final Random SHARED = new Random(mix(0x4D41544852L));

    /** Puts the shared generator back to its first state, as a fresh exact run has it. */
    public static void reset() {
        SHARED.setSeed(mix(0x4D41544852L));
    }

    /** util.Randoms.random() in an exact run. */
    public static double random() {
        return SHARED.nextDouble();
    }

    /**
     * util.Randoms.create(0x454E544954590000L + entityId) in an exact run. It takes the id, not the entity: naming the
     * Entity class here would load it with the agent, before it could be rewritten.
     */
    public static Random entityRandom(int entityId) {
        return new Random(mix(0x454E544954590000L + entityId));
    }
}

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
                if (name == null || !name.startsWith("net/minecraft/world/entity/")) {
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

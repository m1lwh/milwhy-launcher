package milwhy.agent;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;

import milwhy.agent.shaded.org.objectweb.asm.ClassReader;
import milwhy.agent.shaded.org.objectweb.asm.ClassVisitor;
import milwhy.agent.shaded.org.objectweb.asm.ClassWriter;
import milwhy.agent.shaded.org.objectweb.asm.MethodVisitor;
import milwhy.agent.shaded.org.objectweb.asm.Opcodes;

public final class MilwhyTransformer implements ClassFileTransformer {
    public MilwhyTransformer() {}

    private static final String SESSION_SERVICE =
            "com/mojang/authlib/yggdrasil/YggdrasilMinecraftSessionService";
    private static final String TAB_OVERLAY_DEOBF =
            "net.minecraft.client.gui.components.PlayerTabOverlay";
    private static final String TAB_DECORATE_DESC =
            "(Lnet/minecraft/client/multiplayer/PlayerInfo;"
                    + "Lnet/minecraft/network/chat/MutableComponent;)"
                    + "Lnet/minecraft/network/chat/Component;";
    private static final String TAB_DECORATE_DEOBF = "decorateName";
    private static final String RENAMED_PREFIX = "milwhy$";
    private static final boolean TAB_ENABLED =
            !"false".equalsIgnoreCase(System.getProperty("milwhy.tab", "true"));

    @Override
    public byte[] transform(ClassLoader loader, String className, Class<?> classBeingRedefined,
                            ProtectionDomain protectionDomain, byte[] classfileBuffer) {
        if (className == null) {
            return null;
        }
        if (loader != null && loader != MilwhyTransformer.class.getClassLoader()) {
            MilwhyHook.setGameLoader(loader);
        }
        try {
            if (SESSION_SERVICE.equals(className)) {
                return transformSessionService(classfileBuffer);
            }
        } catch (Throwable t) {
            MilwhyHook.log("transform " + className + " failed: " + t);
        }
        if (!TAB_ENABLED) {
            return null;
        }
        try {
            MilwhyMapping mapping = MilwhyMapping.get();
            String tabClass = mapping.obfClass(TAB_OVERLAY_DEOBF);
            if (tabClass.replace('.', '/').equals(className)) {
                return transformTabOverlay(classfileBuffer, className);
            }
        } catch (Throwable t) {
            MilwhyHook.log("transform " + className + " failed: " + t);
        }
        return null;
    }

    private static byte[] transformSessionService(byte[] bytes) {
        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        final int[] changed = {0};
        ClassVisitor visitor = new ClassVisitor(Opcodes.ASM9, writer) {
            @Override
            public MethodVisitor visitMethod(int access, String name, String descriptor,
                                             String signature, String[] exceptions) {
                if ("getTextures".equals(name)
                        && "(Lcom/mojang/authlib/GameProfile;Z)Ljava/util/Map;".equals(descriptor)) {
                    changed[0]++;
                    MethodVisitor mv = super.visitMethod(access, name, descriptor,
                            signature, exceptions);
                    return new MethodVisitor(Opcodes.ASM9, mv) {
                        @Override
                        public void visitCode() {
                            super.visitCode();
                            mv.visitVarInsn(Opcodes.ALOAD, 1);
                            mv.visitMethodInsn(Opcodes.INVOKESTATIC, "milwhy/agent/MilwhyHook",
                                    "augmentProfileSync",
                                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                                    false);
                            mv.visitTypeInsn(Opcodes.CHECKCAST, "com/mojang/authlib/GameProfile");
                            mv.visitVarInsn(Opcodes.ASTORE, 1);
                        }
                    };
                }
                if ("getPackedTextures".equals(name)
                        && "(Lcom/mojang/authlib/GameProfile;)Lcom/mojang/authlib/properties/Property;"
                                .equals(descriptor)) {
                    changed[0]++;
                    String renamed = RENAMED_PREFIX + name;
                    boolean isStatic = (access & Opcodes.ACC_STATIC) != 0;
                    // Keep the public method as a small wrapper: the original
                    // body is renamed and its result is passed through the hook.
                    MethodVisitor wrapper = super.visitMethod(access, name, descriptor,
                            signature, exceptions);
                    wrapper.visitCode();
                    if (isStatic) {
                        wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                        wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                        wrapper.visitMethodInsn(Opcodes.INVOKESTATIC, SESSION_SERVICE,
                                renamed, descriptor, false);
                        wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                    } else {
                        wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                        wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                        wrapper.visitMethodInsn(Opcodes.INVOKEVIRTUAL, SESSION_SERVICE,
                                renamed, descriptor, false);
                        wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                    }
                    wrapper.visitInsn(Opcodes.SWAP);
                    wrapper.visitMethodInsn(Opcodes.INVOKESTATIC, "milwhy/agent/MilwhyHook",
                            "selectPackedTextures",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                            false);
                    wrapper.visitTypeInsn(Opcodes.CHECKCAST,
                            "com/mojang/authlib/properties/Property");
                    wrapper.visitInsn(Opcodes.ARETURN);
                    wrapper.visitMaxs(3, 2);
                    wrapper.visitEnd();
                    return super.visitMethod(access, renamed, descriptor, signature, exceptions);
                }
                return super.visitMethod(access, name, descriptor, signature, exceptions);
            }
        };
        reader.accept(visitor, 0);
        if (changed[0] > 0) {
            MilwhyHook.log("transformed SessionService methods=" + changed[0]);
            return writer.toByteArray();
        }
        return null;
    }

    private static byte[] transformTabOverlay(byte[] bytes, String owner) {
        MilwhyMapping mapping = MilwhyMapping.get();
        MilwhyMapping.MethodInfo target =
                mapping.method(TAB_OVERLAY_DEOBF, TAB_DECORATE_DEOBF, TAB_DECORATE_DESC);
        if (target == null) {
            return null;
        }
        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        final int[] changed = {0};
        final String returnInternal = returnInternalName(target.obfDesc);
        ClassVisitor visitor = new ClassVisitor(Opcodes.ASM9, writer) {
            @Override
            public MethodVisitor visitMethod(int access, String name, String descriptor,
                                             String signature, String[] exceptions) {
                if (!target.obfName.equals(name) || !target.obfDesc.equals(descriptor)) {
                    return super.visitMethod(access, name, descriptor, signature, exceptions);
                }
                changed[0]++;
                String renamed = RENAMED_PREFIX + name;
                boolean isStatic = (access & Opcodes.ACC_STATIC) != 0;
                MethodVisitor wrapper = super.visitMethod(access, name, descriptor,
                        signature, exceptions);
                wrapper.visitCode();
                if (isStatic) {
                    wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                    wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                    wrapper.visitMethodInsn(Opcodes.INVOKESTATIC, owner,
                            renamed, descriptor, false);
                    wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                } else {
                    wrapper.visitVarInsn(Opcodes.ALOAD, 0);
                    wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                    wrapper.visitVarInsn(Opcodes.ALOAD, 2);
                    int opcode = (access & Opcodes.ACC_PRIVATE) != 0
                            ? Opcodes.INVOKESPECIAL : Opcodes.INVOKEVIRTUAL;
                    wrapper.visitMethodInsn(opcode, owner, renamed, descriptor, false);
                    wrapper.visitVarInsn(Opcodes.ALOAD, 1);
                }
                wrapper.visitInsn(Opcodes.SWAP);
                wrapper.visitMethodInsn(Opcodes.INVOKESTATIC, "milwhy/agent/MilwhyTabHook",
                        "decorate",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        false);
                wrapper.visitTypeInsn(Opcodes.CHECKCAST, returnInternal);
                wrapper.visitInsn(Opcodes.ARETURN);
                wrapper.visitMaxs(3, 3);
                wrapper.visitEnd();
                return super.visitMethod(access, renamed, descriptor, signature, exceptions);
            }
        };
        reader.accept(visitor, 0);
        if (changed[0] > 0) {
            MilwhyHook.log("transformed PlayerTabOverlay.decorateName");
            return writer.toByteArray();
        }
        return null;
    }

    private static String returnInternalName(String desc) {
        int close = desc.indexOf(')');
        if (close >= 0 && close + 2 < desc.length() && desc.charAt(close + 1) == 'L') {
            int semi = desc.indexOf(';', close + 2);
            if (semi > 0) {
                return desc.substring(close + 2, semi);
            }
        }
        return "java/lang/Object";
    }
}

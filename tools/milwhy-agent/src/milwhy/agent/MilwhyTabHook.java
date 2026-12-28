package milwhy.agent;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.List;

/** Prepends the Milwhy glyph to the TAB name of Milwhy accounts. */
public final class MilwhyTabHook {
    private static volatile Object iconStyle;
    private static volatile boolean styleFailed;

    private MilwhyTabHook() {}

    public static Object decorate(Object info, Object name) {
        try {
            if (info == null || name == null) {
                return name;
            }
            Object profile = MilwhyHook.invokeMapped(info,
                    "net.minecraft.client.multiplayer.PlayerInfo",
                    "getProfile",
                    "()Lcom/mojang/authlib/GameProfile;");
            if (profile == null) {
                return name;
            }
            if (!MilwhyHook.isMilwhy(
                    MilwhyHook.profileId(profile), MilwhyHook.profileName(profile))) {
                return name;
            }
            Object style = iconStyle();
            if (style == null) {
                return name;
            }
            Object result = literal("");
            Object icon = literal("\uE000");
            icon = MilwhyHook.invokeMapped(icon,
                    "net.minecraft.network.chat.MutableComponent",
                    "withStyle",
                    "(Lnet/minecraft/network/chat/Style;)"
                            + "Lnet/minecraft/network/chat/MutableComponent;",
                    style);
            MilwhyHook.invokeMapped(result,
                    "net.minecraft.network.chat.MutableComponent",
                    "append",
                    "(Lnet/minecraft/network/chat/Component;)"
                            + "Lnet/minecraft/network/chat/MutableComponent;",
                    icon);
            MilwhyHook.invokeMapped(result,
                    "net.minecraft.network.chat.MutableComponent",
                    "append",
                    "(Lnet/minecraft/network/chat/Component;)"
                            + "Lnet/minecraft/network/chat/MutableComponent;",
                    name);
            return result;
        } catch (Throwable t) {
            MilwhyHook.log("tab decorate failed: " + t);
            return name;
        }
    }

    private static Object literal(String text) throws Exception {
        return MilwhyHook.invokeStaticMapped(
                "net.minecraft.network.chat.Component",
                "nullToEmpty",
                "(Ljava/lang/String;)Lnet/minecraft/network/chat/Component;",
                text);
    }

    private static Object iconStyle() {
        Object style = iconStyle;
        if (style != null || styleFailed) {
            return style;
        }
        synchronized (MilwhyTabHook.class) {
            if (iconStyle != null || styleFailed) {
                return iconStyle;
            }
            try {
                Class<?> styleCls = MilwhyHook.resolveClass("net.minecraft.network.chat.Style");
                if (styleCls == null) {
                    styleFailed = true;
                    return null;
                }
                Class<?> resCls = MilwhyHook.resolveClass("net.minecraft.resources.Identifier");
                String resName = "net.minecraft.resources.Identifier";
                if (resCls == null) {
                    resCls = MilwhyHook.resolveClass("net.minecraft.resources.ResourceLocation");
                    resName = "net.minecraft.resources.ResourceLocation";
                }
                if (resCls == null) {
                    styleFailed = true;
                    return null;
                }
                Object resource = createResource(resCls, resName);
                Field emptyField = MilwhyHook.mappedField(
                        styleCls, "net.minecraft.network.chat.Style", "EMPTY");
                if (emptyField == null) {
                    styleFailed = true;
                    return null;
                }
                Object empty = emptyField.get(null);
                Method withFont = findOneArgMethod(styleCls, "net.minecraft.network.chat.Style", "withFont");
                if (withFont == null) {
                    styleFailed = true;
                    return null;
                }
                Class<?> param = withFont.getParameterTypes()[0];
                Object fontArg = resource;
                if (!param.isInstance(resource)) {
                    fontArg = createFontDescription(resource);
                    if (fontArg == null || !param.isInstance(fontArg)) {
                        styleFailed = true;
                        return null;
                    }
                }
                withFont.setAccessible(true);
                style = withFont.invoke(empty, fontArg);
                iconStyle = style;
                return style;
            } catch (Throwable t) {
                MilwhyHook.log("tab style failed: " + t);
                styleFailed = true;
                return null;
            }
        }
    }

    private static Object createResource(Class<?> resCls, String deobfName) throws Exception {
        try {
            String desc = "(Ljava/lang/String;Ljava/lang/String;)L"
                    + deobfName.replace('.', '/') + ";";
            Object value = MilwhyHook.invokeStaticMapped(
                    deobfName, "fromNamespaceAndPath", desc, "milwhy", "icon");
            if (value != null) {
                return value;
            }
        } catch (Throwable ignored) {}
        Constructor<?> ctor = resCls.getDeclaredConstructor(String.class, String.class);
        ctor.setAccessible(true);
        return ctor.newInstance("milwhy", "icon");
    }

    private static Object createFontDescription(Object resource) throws Exception {
        Class<?> cls = null;
        ClassLoader resLoader = resource.getClass().getClassLoader();
        if (resLoader != null) {
            try {
                cls = Class.forName("net.minecraft.network.chat.FontDescription$Resource",
                        true, resLoader);
            } catch (Throwable ignored) {}
        }
        if (cls == null) {
            try {
                cls = Class.forName("net.minecraft.network.chat.FontDescription$Resource",
                        true, Thread.currentThread().getContextClassLoader());
            } catch (Throwable ignored) {}
        }
        if (cls == null) {
            cls = Class.forName("net.minecraft.network.chat.FontDescription$Resource");
        }
        for (Constructor<?> c : cls.getDeclaredConstructors()) {
            if (c.getParameterCount() == 1
                    && c.getParameterTypes()[0].isAssignableFrom(resource.getClass())) {
                c.setAccessible(true);
                return c.newInstance(resource);
            }
        }
        return null;
    }

    private static Method findOneArgMethod(Class<?> cls, String deobfClass, String deobfName)
            throws Exception {
        List<MilwhyMapping.MethodInfo> candidates =
                MilwhyHook.mappedMethodCandidates(deobfClass, deobfName);
        for (MilwhyMapping.MethodInfo info : candidates) {
            if (!info.obfDesc.startsWith("(") || info.obfDesc.indexOf(')') < 0) {
                continue;
            }
            String args = info.obfDesc.substring(1, info.obfDesc.indexOf(')'));
            if (args.isEmpty() || args.startsWith("[")) {
                continue;
            }
            int next = args.indexOf(';');
            String paramTypeName = null;
            if (args.startsWith("L") && next > 0 && next == args.length() - 1) {
                paramTypeName = args.substring(1, next).replace('/', '.');
            } else if (!args.startsWith("L")) {
                paramTypeName = primitiveOrVoid(args);
            }
            if (paramTypeName == null) {
                continue;
            }
            try {
                ClassLoader loader = cls.getClassLoader();
                if (loader == null) {
                    loader = Thread.currentThread().getContextClassLoader();
                }
                Class<?> param = loader != null
                        ? Class.forName(paramTypeName, false, loader)
                        : Class.forName(paramTypeName);
                Method m = cls.getMethod(info.obfName, param);
                return m;
            } catch (Throwable ignored) {}
        }
        // Identity fallback for unobfuscated versions.
        for (Method m : cls.getMethods()) {
            if (m.getName().equals(deobfName) && m.getParameterCount() == 1) {
                return m;
            }
        }
        return null;
    }

    private static String primitiveOrVoid(String token) {
        switch (token) {
            case "Z": return "boolean";
            case "B": return "byte";
            case "C": return "char";
            case "S": return "short";
            case "I": return "int";
            case "J": return "long";
            case "F": return "float";
            case "D": return "double";
            default: return null;
        }
    }
}

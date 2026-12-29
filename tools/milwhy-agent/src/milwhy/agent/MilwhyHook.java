package milwhy.agent;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Executor;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.function.Supplier;

/** Fetches signed Milwhy textures for player UUIDs and augments profiles. */
public final class MilwhyHook {
    private static volatile String apiBase = "https://milwhy-launcher-api.onrender.com";
    private static volatile ClassLoader gameLoader;
    private static final long RETRY_MS = 30_000L;
    private static final long SYNC_WAIT_MS = 8_000L;
    private static final Map<UUID, Entry> CACHE = new ConcurrentHashMap<>();
    private static final ExecutorService POOL = Executors.newFixedThreadPool(2, r -> {
        Thread t = new Thread(r, "MilwhyTextureFetch");
        t.setDaemon(true);
        return t;
    });
    private static final ScheduledExecutorService CAPE_POOL = Executors.newScheduledThreadPool(2, r -> {
        Thread t = new Thread(r, "MilwhyAnimatedCape");
        t.setDaemon(true);
        return t;
    });

    private MilwhyHook() {}

    static void log(String msg) {
        try {
            java.io.File f = new java.io.File(System.getProperty("java.io.tmpdir", "/tmp"),
                    "milwhy-agent.log");
            try (java.io.FileWriter w = new java.io.FileWriter(f, true)) {
                w.write(System.currentTimeMillis() + " " + msg + "\n");
            }
        } catch (Throwable ignored) {}
    }

    public static void setApiBase(String base) {
        apiBase = base;
        log("api=" + base);
    }

    static void setGameLoader(ClassLoader loader) {
        if (loader != null) {
            gameLoader = loader;
        }
    }

    private static final class Entry {
        volatile boolean finished;
        volatile boolean milwhy;
        volatile long lastAttempt;
        volatile long attemptSeq;
        volatile boolean fetching;
        volatile String textureValue;
        volatile String textureSignature;
        volatile String name;
        volatile String remoteProfileId;
        volatile boolean animatedCape;
        volatile List<CapeFrame> capeFrames;
        volatile boolean capeDownloadStarted;
        volatile long capeFrameDelayMs = 100L;
    }

    private static final class CapeFrame {
        final String url;
        final long durationMs;

        CapeFrame(String url, long durationMs) {
            this.url = url;
            this.durationMs = durationMs;
        }
    }

    private static final class CapeAnimationData {
        final List<Object> frames;
        final long[] durations;

        CapeAnimationData(List<Object> frames, long[] durations) {
            this.frames = frames;
            this.durations = durations;
        }
    }

    private static final class CapeAnimation {
        final Object minecraft;
        final Object location;
        final List<Object> frames;
        final long[] durations;
        volatile Object texture;
        volatile boolean installed;
        volatile int frameIndex;
        volatile long nextFrameAtNanos;
        volatile long lastApplyAttemptNanos;
        volatile int warnCount;

        CapeAnimation(Object minecraft, Object location, List<Object> frames, long[] durations) {
            this.minecraft = minecraft;
            this.location = location;
            this.frames = frames;
            this.durations = durations;
        }
    }

    private static final Map<Object, CapeAnimation> CAPE_ANIMATIONS = new ConcurrentHashMap<>();

    static boolean isMilwhy(UUID id, String name) {
        if (id == null) {
            return false;
        }
        Entry entry = ensureFetch(id, name);
        return entry != null && entry.milwhy;
    }

    /**
     * Called from transformed authlib YggdrasilMinecraftSessionService.getTextures
     * (legacy authlib). Runs on the background skin-loading executor, so it is
     * safe to wait briefly for the texture lookup to finish.
     */
    public static Object augmentProfileSync(Object profile) {
        if (profile == null) {
            return null;
        }
        try {
            UUID id = profileId(profile);
            if (id == null) {
                return profile;
            }
            Entry entry = ensureFetch(id, profileName(profile));
            if (entry == null) {
                return profile;
            }
            long seq = entry.attemptSeq;
            if (!entry.finished) {
                long deadline = System.currentTimeMillis() + SYNC_WAIT_MS;
                synchronized (entry) {
                    while (!entry.finished && entry.fetching) {
                        long left = deadline - System.currentTimeMillis();
                        if (left <= 0) {
                            break;
                        }
                        entry.wait(left);
                    }
                }
            }
            if (entry.milwhy && entry.textureValue != null && entry.textureSignature != null) {
                return applyTexture(profile, entry.textureValue, entry.textureSignature);
            }
        } catch (Throwable t) {
            log("augment sync failed: " + t);
        }
        return profile;
    }

    /**
     * Called from transformed authlib getPackedTextures (modern authlib).
     * Returns a signed Milwhy textures property once available, otherwise
     * the original method result.
     */
    public static Object selectPackedTextures(Object profile, Object original) {
        if (profile == null) {
            return original;
        }
        try {
            UUID id = profileId(profile);
            if (id == null) {
                return original;
            }
            Entry entry = ensureFetch(id, profileName(profile));
            if (entry != null && entry.milwhy
                    && entry.textureValue != null && entry.textureSignature != null) {
                return newProperty(profile.getClass().getClassLoader(),
                        entry.textureValue, entry.textureSignature);
            }
        } catch (Throwable t) {
            log("packed textures failed: " + t);
        }
        return original;
    }

    private static Entry ensureFetch(UUID id, String name) {
        Entry entry = CACHE.computeIfAbsent(id, k -> new Entry());
        if (name != null && !name.isEmpty()) {
            entry.name = name;
        }
        if (!entry.finished && System.currentTimeMillis() - entry.lastAttempt > RETRY_MS) {
            synchronized (entry) {
                if (!entry.finished && System.currentTimeMillis() - entry.lastAttempt > RETRY_MS) {
                    entry.lastAttempt = System.currentTimeMillis();
                    entry.fetching = true;
                    try {
                        POOL.submit(() -> fetch(id, entry));
                    } catch (Throwable ignored) {
                        entry.fetching = false;
                    }
                }
            }
        }
        return entry;
    }

    static UUID profileId(Object profile) {
        if (profile == null) {
            return null;
        }
        for (String name : new String[]{"id", "getId"}) {
            try {
                Method m = profile.getClass().getMethod(name);
                Object v = m.invoke(profile);
                if (v instanceof UUID) {
                    return (UUID) v;
                }
            } catch (Throwable ignored) {}
        }
        return null;
    }

    static String profileName(Object profile) {
        if (profile == null) {
            return null;
        }
        for (String name : new String[]{"name", "getName"}) {
            try {
                Method m = profile.getClass().getMethod(name);
                Object v = m.invoke(profile);
                if (v instanceof String) {
                    return (String) v;
                }
            } catch (Throwable ignored) {}
        }
        return null;
    }

    private static Object profileProperties(Object profile) {
        for (String name : new String[]{"properties", "getProperties"}) {
            try {
                Method m = profile.getClass().getMethod(name);
                return m.invoke(profile);
            } catch (Throwable ignored) {}
        }
        return null;
    }

    private static Class<?> classForName(String name, ClassLoader loader) throws ClassNotFoundException {
        if (loader != null) {
            return Class.forName(name, true, loader);
        }
        ClassLoader game = gameLoader;
        if (game != null) {
            try {
                return Class.forName(name, true, game);
            } catch (ClassNotFoundException ignored) {}
        }
        ClassLoader ctx = Thread.currentThread().getContextClassLoader();
        if (ctx != null) {
            try {
                return Class.forName(name, true, ctx);
            } catch (ClassNotFoundException ignored) {}
        }
        return Class.forName(name, true, MilwhyHook.class.getClassLoader());
    }

    private static Object newProperty(ClassLoader loader, String value, String signature)
            throws Exception {
        Class<?> cls = classForName("com.mojang.authlib.properties.Property", loader);
        Constructor<?> c = cls.getConstructor(String.class, String.class, String.class);
        return c.newInstance("textures", value, signature);
    }

    private static Method findPlainMethod(Class<?> cls, String name, int argCount) {
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            for (Method m : c.getMethods()) {
                if (m.getName().equals(name) && m.getParameterCount() == argCount) {
                    m.setAccessible(true);
                    return m;
                }
            }
        }
        return null;
    }

    private static Object invokePlain(Object target, String name, Object... args) throws Exception {
        Method m = findPlainMethod(target.getClass(), name, args.length);
        if (m == null) {
            throw new NoSuchMethodException(target.getClass().getName() + "." + name);
        }
        try {
            return m.invoke(target, args);
        } catch (InvocationTargetException e) {
            Throwable cause = e.getCause();
            if (cause instanceof Exception) {
                throw (Exception) cause;
            }
            throw e;
        }
    }

    private static Object applyTexture(Object profile, String value, String signature) {
        try {
            Object prop = newProperty(profile.getClass().getClassLoader(), value, signature);
            Object props = profileProperties(profile);
            if (props == null) {
                return profile;
            }
            try {
                invokePlain(props, "removeAll", "textures");
                invokePlain(props, "put", "textures", prop);
                return profile;
            } catch (Throwable mutationFailed) {
                // Some profiles expose an immutable PropertyMap; build a copy.
                Object newProps = copyPropertyMap(props, prop);
                Constructor<?> c = profile.getClass().getConstructor(
                        UUID.class, String.class, newProps.getClass());
                return c.newInstance(profileId(profile), profileName(profile), newProps);
            }
        } catch (Throwable t) {
            log("apply texture failed: " + t);
            return profile;
        }
    }

    private static Object copyPropertyMap(Object oldProps, Object textureProp) throws Exception {
        ClassLoader loader = oldProps.getClass().getClassLoader();
        Class<?> mapCls = classForName("com.mojang.authlib.properties.PropertyMap", loader);
        Object newMap = null;
        try {
            Constructor<?> noArg = mapCls.getConstructor();
            newMap = noArg.newInstance();
        } catch (NoSuchMethodException ignored) {}
        if (newMap == null) {
            Class<?> multimapCls = classForName(
                    "com.google.common.collect.LinkedHashMultimap", loader);
            Object multimap = multimapCls.getMethod("create").invoke(null);
            for (Constructor<?> c : mapCls.getConstructors()) {
                if (c.getParameterCount() == 1
                        && c.getParameterTypes()[0].isInstance(multimap)) {
                    newMap = c.newInstance(multimap);
                    break;
                }
            }
        }
        if (newMap == null) {
            throw new IllegalStateException("No PropertyMap constructor");
        }
        Object entriesObj = invokePlain(oldProps, "entries");
        if (entriesObj instanceof Collection) {
            for (Object item : (Collection<?>) entriesObj) {
                if (!(item instanceof Map.Entry)) {
                    continue;
                }
                Map.Entry<?, ?> e = (Map.Entry<?, ?>) item;
                if ("textures".equals(e.getKey())) {
                    continue;
                }
                invokePlain(newMap, "put", e.getKey(), e.getValue());
            }
        }
        invokePlain(newMap, "put", "textures", textureProp);
        return newMap;
    }

    static Class<?> resolveClass(String deobf) {
        String obf = MilwhyMapping.get().obfClass(deobf);
        try {
            return classForName(obf, null);
        } catch (ClassNotFoundException e) {
            return null;
        }
    }

    private static Class<?>[] parameterTypes(String desc) throws ClassNotFoundException {
        List<Class<?>> types = new ArrayList<>();
        int i = 1;
        int end = desc.indexOf(')');
        if (end < 0) {
            end = desc.length();
        }
        while (i < end) {
            char c = desc.charAt(i);
            int dims = 0;
            while (c == '[') {
                dims++;
                i++;
                c = desc.charAt(i);
            }
            Class<?> type;
            switch (c) {
                case 'B': type = byte.class; i++; break;
                case 'C': type = char.class; i++; break;
                case 'D': type = double.class; i++; break;
                case 'F': type = float.class; i++; break;
                case 'I': type = int.class; i++; break;
                case 'J': type = long.class; i++; break;
                case 'S': type = short.class; i++; break;
                case 'Z': type = boolean.class; i++; break;
                case 'V': type = void.class; i++; break;
                case 'L': {
                    int semi = desc.indexOf(';', i);
                    String name = desc.substring(i + 1, semi).replace('/', '.');
                    type = classForName(name, null);
                    i = semi + 1;
                    break;
                }
                default:
                    throw new ClassNotFoundException("bad descriptor " + desc);
            }
            for (int d = 0; d < dims; d++) {
                type = java.lang.reflect.Array.newInstance(type, 0).getClass();
            }
            types.add(type);
        }
        return types.toArray(new Class<?>[0]);
    }

    private static Method findMappedMethod(Class<?> cls, String deobfClass, String deobfMethod,
                                           String deobfDesc) throws Exception {
        MilwhyMapping.MethodInfo info =
                MilwhyMapping.get().method(deobfClass, deobfMethod, deobfDesc);
        if (info == null) {
            return null;
        }
        Class<?>[] params = parameterTypes(info.obfDesc);
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            try {
                Method m = c.getMethod(info.obfName, params);
                m.setAccessible(true);
                return m;
            } catch (NoSuchMethodException ignored) {}
        }
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            try {
                Method m = c.getDeclaredMethod(info.obfName, params);
                m.setAccessible(true);
                return m;
            } catch (NoSuchMethodException ignored) {}
        }
        // Last resort: search by mapped name and parameter count (descriptor
        // type mapping can be incomplete for interfaces or renamed classes).
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            for (Method m : c.getDeclaredMethods()) {
                if (m.getName().equals(info.obfName) && m.getParameterCount() == params.length) {
                    m.setAccessible(true);
                    return m;
                }
            }
        }
        throw new NoSuchMethodException(cls.getName() + "." + info.obfName + info.obfDesc);
    }

    static Object invokeMapped(Object target, String deobfClass, String deobfMethod,
                               String deobfDesc, Object... args) throws Exception {
        Class<?> cls = target instanceof Class ? (Class<?>) target : target.getClass();
        Method m = findMappedMethod(cls, deobfClass, deobfMethod, deobfDesc);
        if (m == null) {
            return null;
        }
        try {
            return m.invoke(target instanceof Class ? null : target, args);
        } catch (InvocationTargetException e) {
            Throwable cause = e.getCause();
            if (cause instanceof Exception) {
                throw (Exception) cause;
            }
            throw e;
        }
    }

    static Object invokeStaticMapped(String deobfClass, String deobfMethod,
                                     String deobfDesc, Object... args) throws Exception {
        Class<?> cls = resolveClass(deobfClass);
        if (cls == null) {
            throw new ClassNotFoundException(deobfClass);
        }
        return invokeMapped(cls, deobfClass, deobfMethod, deobfDesc, args);
    }

    static List<MilwhyMapping.MethodInfo> mappedMethodCandidates(String deobfClass,
                                                                  String deobfName) {
        List<MilwhyMapping.MethodInfo> list =
                MilwhyMapping.get().methodCandidates(deobfClass, deobfName);
        if (!list.isEmpty()) {
            return list;
        }
        List<MilwhyMapping.MethodInfo> fallback = new ArrayList<>();
        Class<?> cls = resolveClass(deobfClass);
        if (cls != null) {
            for (Method m : cls.getMethods()) {
                if (m.getName().equals(deobfName)) {
                    String desc = descriptorOf(m);
                    fallback.add(new MilwhyMapping.MethodInfo(desc, m.getName(), desc));
                }
            }
        }
        return fallback;
    }

    private static String descriptorOf(Method m) {
        StringBuilder sb = new StringBuilder("(");
        for (Class<?> p : m.getParameterTypes()) {
            sb.append(descriptorOf(p));
        }
        sb.append(')').append(descriptorOf(m.getReturnType()));
        return sb.toString();
    }

    private static String descriptorOf(Class<?> c) {
        if (c == void.class) return "V";
        if (c == boolean.class) return "Z";
        if (c == byte.class) return "B";
        if (c == char.class) return "C";
        if (c == short.class) return "S";
        if (c == int.class) return "I";
        if (c == long.class) return "J";
        if (c == float.class) return "F";
        if (c == double.class) return "D";
        if (c.isArray()) return c.getName().replace('.', '/');
        return "L" + c.getName().replace('.', '/') + ";";
    }

    static Field mappedField(Class<?> cls, String deobfClass, String deobfField) {
        String obf = MilwhyMapping.get().field(deobfClass, deobfField);
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            try {
                Field f = c.getDeclaredField(obf);
                f.setAccessible(true);
                return f;
            } catch (NoSuchFieldException ignored) {}
        }
        return null;
    }

    private static String httpRead(HttpURLConnection conn) throws Exception {
        try (InputStream in = conn.getInputStream()) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
                if (out.size() > 256 * 1024) {
                    break;
                }
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static HttpURLConnection open(String path) throws Exception {
        HttpURLConnection conn = (HttpURLConnection) new URL(apiBase + path).openConnection();
        conn.setConnectTimeout(5_000);
        conn.setReadTimeout(8_000);
        conn.setInstanceFollowRedirects(true);
        conn.setRequestProperty("User-Agent", "MilwhyLauncher/0.1");
        return conn;
    }

    private static long clampCapeDelay(long value) {
        return Math.max(20L, Math.min(value, 2_000L));
    }

    private static void parseProfile(String body, Entry entry) {
        Object parsed = new JsonParser(body).parse();
        String value = null;
        String signature = null;
        boolean animatedCape = false;
        long frameDelayMs = 100L;
        List<CapeFrame> capeFrames = null;
        if (parsed instanceof Map) {
            Map<?, ?> profile = (Map<?, ?>) parsed;
            animatedCape = Boolean.TRUE.equals(profile.get("milwhyAnimatedCape"));
            Object delay = profile.get("milwhyCapeFrameDelayMs");
            if (delay instanceof Number) {
                frameDelayMs = clampCapeDelay(((Number) delay).longValue());
            }
            Object framesObj = profile.get("milwhyCapeFrames");
            if (framesObj instanceof List) {
                List<CapeFrame> parsedFrames = new ArrayList<>();
                for (Object item : (List<?>) framesObj) {
                    if (!(item instanceof Map)) continue;
                    Map<?, ?> frame = (Map<?, ?>) item;
                    Object url = frame.get("url");
                    if (!(url instanceof String)) continue;
                    String cleanUrl = ((String) url).trim();
                    if (!cleanUrl.startsWith("http://") && !cleanUrl.startsWith("https://")) continue;
                    long duration = frameDelayMs;
                    Object d = frame.get("durationMs");
                    if (d instanceof Number) {
                        duration = clampCapeDelay(((Number) d).longValue());
                    }
                    parsedFrames.add(new CapeFrame(cleanUrl, duration));
                }
                if (parsedFrames.size() >= 2) {
                    capeFrames = parsedFrames;
                }
            }
            Object props = profile.get("properties");
            if (props instanceof List) {
                for (Object item : (List<?>) props) {
                    if (item instanceof Map) {
                        Map<?, ?> m = (Map<?, ?>) item;
                        if ("textures".equals(m.get("name")) && m.get("value") instanceof String) {
                            value = (String) m.get("value");
                            Object sig = m.get("signature");
                            if (sig instanceof String) {
                                signature = (String) sig;
                            }
                            break;
                        }
                    }
                }
            }
        }
        if (value != null && signature != null) {
            entry.textureValue = value;
            entry.textureSignature = signature;
            entry.animatedCape = animatedCape && capeFrames != null;
            if (capeFrames != null) {
                entry.capeFrames = capeFrames;
            }
            entry.capeFrameDelayMs = frameDelayMs;
        }
    }

    private static void startCapeAnimation(UUID id, Entry entry) {
        if (!entry.animatedCape || entry.capeFrames == null || entry.capeFrames.size() < 2) return;
        final List<CapeFrame> specs = entry.capeFrames;
        synchronized (entry) {
            if (entry.capeDownloadStarted) return;
            entry.capeDownloadStarted = true;
        }
        POOL.submit(() -> downloadCapeFrames(id, specs));
    }

    private static String lookupByName(String name) {
        if (name == null || name.isEmpty()) {
            return null;
        }
        HttpURLConnection conn = null;
        try {
            conn = open("/api/profiles/minecraft");
            conn.setRequestMethod("POST");
            conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type", "application/json; charset=utf-8");
            String escaped = name.replace("\\", "\\\\").replace("\"", "\\\"");
            byte[] payload = ("[\"" + escaped + "\"]").getBytes(StandardCharsets.UTF_8);
            conn.setFixedLengthStreamingMode(payload.length);
            try (java.io.OutputStream out = conn.getOutputStream()) {
                out.write(payload);
            }
            int code = conn.getResponseCode();
            if (code != 200) {
                log("lookup " + name + " -> HTTP " + code);
                return null;
            }
            Object parsed = new JsonParser(httpRead(conn)).parse();
            if (parsed instanceof List && !((List<?>) parsed).isEmpty()) {
                Object first = ((List<?>) parsed).get(0);
                if (first instanceof Map) {
                    Object id = ((Map<?, ?>) first).get("id");
                    if (id instanceof String) {
                        return (String) id;
                    }
                }
            }
        } catch (Throwable t) {
            log("lookup " + name + " error " + t);
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
        }
        return null;
    }

    private static void fetch(UUID id, Entry entry) {
        HttpURLConnection conn = null;
        try {
            String clean = id.toString().replace("-", "");
            entry.remoteProfileId = clean;
            conn = open("/sessionserver/session/minecraft/profile/" + clean);
            int code = conn.getResponseCode();
            log("fetch " + id + " name=" + entry.name + " -> HTTP " + code);
            if (code == 200) {
                parseProfile(httpRead(conn), entry);
                entry.milwhy = true;
                entry.finished = true;
                log("fetch " + id + " milwhy=" + entry.milwhy
                        + " textures=" + (entry.textureValue != null));
                if (entry.textureValue != null) {
                    refreshPlayerSkin(id);
                }
                startCapeAnimation(id, entry);
                return;
            }
            if (code == 204 || code == 404) {
                // Offline-mode servers assign a different UUID; resolve the
                // Milwhy account by the visible nickname instead.
                String resolved = lookupByName(entry.name);
                if (resolved == null) {
                    entry.milwhy = false;
                    entry.finished = true;
                    log("fetch " + id + " not milwhy");
                    return;
                }
                if (conn != null) {
                    conn.disconnect();
                    conn = null;
                }
                conn = open("/sessionserver/session/minecraft/profile/"
                        + resolved.replace("-", "").toLowerCase());
                entry.remoteProfileId = resolved.replace("-", "").toLowerCase();
                int code2 = conn.getResponseCode();
                log("fetch by name " + entry.name + " -> " + resolved + " HTTP " + code2);
                if (code2 == 200) {
                    parseProfile(httpRead(conn), entry);
                }
                entry.milwhy = true;
                entry.finished = true;
                if (entry.textureValue != null) {
                    refreshPlayerSkin(id);
                }
                startCapeAnimation(id, entry);
                return;
            }
        } catch (Throwable t) {
            log("fetch " + id + " error " + t);
            // Keep finished=false so a later lookup retries.
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
            synchronized (entry) {
                entry.fetching = false;
                entry.attemptSeq++;
                entry.notifyAll();
            }
        }
    }

    /**
     * Forces a single skin lookup refresh after the Milwhy profile (and its
     * cape texture property) becomes available. Animated capes must never call
     * this per frame: clearing skinLookup drops the whole player skin until the
     * async lookup resolves, which made the cape flicker and reset.
     */
    private static void refreshPlayerSkin(UUID id) {
        try {
            Class<?> mcClass = resolveClass("net.minecraft.client.Minecraft");
            if (mcClass == null) {
                return;
            }
            final Object mc = invokeMapped(mcClass, "net.minecraft.client.Minecraft",
                    "getInstance", "()Lnet/minecraft/client/Minecraft;");
            if (mc == null) {
                return;
            }
            Runnable task = () -> {
                try {
                    Object conn = invokeMapped(mc, "net.minecraft.client.Minecraft",
                            "getConnection",
                            "()Lnet/minecraft/client/multiplayer/ClientPacketListener;");
                    if (conn == null) {
                        return;
                    }
                    Object info = invokeMapped(conn,
                            "net.minecraft.client.multiplayer.ClientPacketListener",
                            "getPlayerInfo",
                            "(Ljava/util/UUID;)Lnet/minecraft/client/multiplayer/PlayerInfo;",
                            id);
                    if (info == null) {
                        return;
                    }
                    Class<?> piClass = resolveClass("net.minecraft.client.multiplayer.PlayerInfo");
                    Field field = mappedField(
                            piClass != null ? piClass : info.getClass(),
                            "net.minecraft.client.multiplayer.PlayerInfo", "skinLookup");
                    if (field == null) {
                        field = mappedField(info.getClass(),
                                "net.minecraft.client.multiplayer.PlayerInfo", "skinLookup");
                    }
                    if (field != null) {
                        field.set(info, null);
                    }
                } catch (Throwable ignored) {}
            };
            if (mc instanceof Executor) {
                ((Executor) mc).execute(task);
            } else {
                try {
                    invokeMapped(mc, "net.minecraft.client.Minecraft", "execute",
                            "(Ljava/lang/Runnable;)V", task);
                } catch (Throwable t) {
                    task.run();
                }
            }
        } catch (Throwable ignored) {}
    }

    private static void downloadCapeFrames(UUID id, List<CapeFrame> specs) {
        List<Object> frames = new ArrayList<>();
        long[] durations = new long[specs.size()];
        try {
            Class<?> niClass = classForName("com.mojang.blaze3d.platform.NativeImage", null);
            if (niClass == null) {
                throw new ClassNotFoundException("NativeImage");
            }
            for (int i = 0; i < specs.size(); i++) {
                CapeFrame spec = specs.get(i);
                HttpURLConnection conn = null;
                try {
                    conn = openUrl(spec.url);
                    int code = conn.getResponseCode();
                    if (code != 200) {
                        log("cape frame HTTP " + code + " " + spec.url);
                        break;
                    }
                    byte[] png = httpBytes(conn);
                    Object image = readNativeImage(niClass, png);
                    if (image == null) break;
                    int w = ((Number) invokePlain(image, "getWidth")).intValue();
                    int h = ((Number) invokePlain(image, "getHeight")).intValue();
                    if (w != 64 || h != 32) {
                        closeNativeImage(image);
                        log("cape frame has invalid size " + w + "x" + h);
                        break;
                    }
                    frames.add(image);
                    durations[i] = spec.durationMs;
                } catch (Throwable t) {
                    log("cape frame download failed: " + t);
                    break;
                } finally {
                    if (conn != null) conn.disconnect();
                }
            }
        } catch (Throwable t) {
            log("animated cape init failed: " + t);
        }
        if (frames.size() != specs.size()) {
            for (Object img : frames) {
                closeNativeImage(img);
            }
            log("animated cape " + id + " disabled: loaded " + frames.size() + "/" + specs.size());
            return;
        }
        log("animated cape " + id + " loaded frames=" + frames.size());
        scheduleCapeBind(id, new CapeAnimationData(frames, durations), 0);
    }

    private static void scheduleCapeBind(UUID id, CapeAnimationData data, int attempt) {
        long delay = attempt == 0 ? 0L : (attempt < 20 ? 250L : 1_000L);
        CAPE_POOL.schedule(() -> bindCapeAnimation(id, data, attempt), delay, TimeUnit.MILLISECONDS);
    }

    private static void bindCapeAnimation(UUID id, CapeAnimationData data, int attempt) {
        try {
            final Object mc = minecraftInstance();
            if (mc == null) {
                scheduleCapeBind(id, data, attempt + 1);
                return;
            }
            executeOnClient(mc, () -> {
                try {
                    Object location = resolveCapeLocation(mc, id);
                    if (location == null) {
                        scheduleCapeBind(id, data, attempt + 1);
                        return;
                    }
                    startCapeAnimation(mc, location, data);
                } catch (Throwable t) {
                    if (attempt < 5) {
                        log("animated cape bind failed: " + t);
                    }
                    scheduleCapeBind(id, data, attempt + 1);
                }
            });
        } catch (Throwable t) {
            if (attempt < 5) {
                log("animated cape bind schedule failed: " + t);
            }
            scheduleCapeBind(id, data, attempt + 1);
        }
    }

    private static Object minecraftInstance() throws Exception {
        Class<?> mcClass = resolveClass("net.minecraft.client.Minecraft");
        if (mcClass == null) return null;
        return invokeMapped(mcClass, "net.minecraft.client.Minecraft", "getInstance",
                "()Lnet/minecraft/client/Minecraft;");
    }

    private static void executeOnClient(Object mc, Runnable task) {
        if (mc instanceof Executor) {
            ((Executor) mc).execute(task);
            return;
        }
        try {
            invokeMapped(mc, "net.minecraft.client.Minecraft", "execute",
                    "(Ljava/lang/Runnable;)V", task);
        } catch (Throwable t) {
            log("client execute failed: " + t);
        }
    }

    private static boolean isResourceLocation(Object value) {
        if (value == null) return false;
        String name = value.getClass().getName();
        return name.contains("ResourceLocation") || name.contains("Identifier")
                || name.startsWith("net.minecraft.resources.");
    }

    private static int parameterCount(String desc) {
        int count = 0;
        int i = 1;
        int end = desc.indexOf(')');
        if (end < 0) end = desc.length();
        while (i < end) {
            char c = desc.charAt(i);
            if (c == '[') {
                i++;
                continue;
            }
            if (c == 'L') {
                int semi = desc.indexOf(';', i);
                i = semi < 0 ? end : semi + 1;
            } else {
                i++;
            }
            count++;
        }
        return count;
    }

    private static boolean parametersMatch(Class<?>[] types, Object[] args) {
        if (types.length != args.length) return false;
        for (int i = 0; i < types.length; i++) {
            Object arg = args[i];
            Class<?> t = types[i];
            if (arg == null) {
                if (t.isPrimitive()) return false;
                continue;
            }
            Class<?> a = arg.getClass();
            if (t.isPrimitive()) {
                if (t == boolean.class && a == Boolean.class) continue;
                if (t == int.class && a == Integer.class) continue;
                if (t == long.class && a == Long.class) continue;
                if (t == float.class && a == Float.class) continue;
                if (t == double.class && a == Double.class) continue;
                if (t == short.class && a == Short.class) continue;
                if (t == byte.class && a == Byte.class) continue;
                if (t == char.class && a == Character.class) continue;
                return false;
            }
            if (!t.isAssignableFrom(a)) return false;
        }
        return true;
    }

    private static Object invokeMappedLoose(Object target, String deobfClass, String deobfMethod,
                                            Object... args) throws Exception {
        Class<?> cls = target instanceof Class ? (Class<?>) target : target.getClass();
        Object receiver = target instanceof Class ? null : target;
        List<MilwhyMapping.MethodInfo> candidates =
                MilwhyMapping.get().methodCandidates(deobfClass, deobfMethod);
        for (MilwhyMapping.MethodInfo info : candidates) {
            if (parameterCount(info.obfDesc) != args.length) continue;
            try {
                Method m = findMappedMethod(cls, deobfClass, deobfMethod, info.deobfDesc);
                if (m == null || !parametersMatch(m.getParameterTypes(), args)) continue;
                m.setAccessible(true);
                try {
                    return m.invoke(receiver, args);
                } catch (InvocationTargetException e) {
                    Throwable cause = e.getCause();
                    if (cause instanceof Exception) throw (Exception) cause;
                    throw e;
                }
            } catch (NoSuchMethodException ignored) {
            }
        }
        for (Class<?> c = cls; c != null; c = c.getSuperclass()) {
            for (Method m : c.getMethods()) {
                if (!m.getName().equals(deobfMethod)) continue;
                if (!parametersMatch(m.getParameterTypes(), args)) continue;
                m.setAccessible(true);
                try {
                    return m.invoke(receiver, args);
                } catch (InvocationTargetException e) {
                    Throwable cause = e.getCause();
                    if (cause instanceof Exception) throw (Exception) cause;
                    throw e;
                }
            }
        }
        return null;
    }

    private static Object invokePlainNoArg(Object target, String... names) {
        if (target == null) return null;
        for (String name : names) {
            try {
                for (Class<?> c = target.getClass(); c != null; c = c.getSuperclass()) {
                    for (Method m : c.getMethods()) {
                        if (m.getName().equals(name) && m.getParameterCount() == 0) {
                            m.setAccessible(true);
                            Object value = m.invoke(target);
                            if (value != null) return value;
                        }
                    }
                }
            } catch (Throwable ignored) {}
        }
        return null;
    }

    private static Object resolveCapeLocation(Object mc, UUID id) throws Exception {
        Object conn = invokeMapped(mc, "net.minecraft.client.Minecraft", "getConnection",
                "()Lnet/minecraft/client/multiplayer/ClientPacketListener;");
        if (conn == null) return null;
        Object info = invokeMapped(conn, "net.minecraft.client.multiplayer.ClientPacketListener",
                "getPlayerInfo",
                "(Ljava/util/UUID;)Lnet/minecraft/client/multiplayer/PlayerInfo;", id);
        if (info == null) return null;
        Object skin = invokeMappedLoose(info, "net.minecraft.client.multiplayer.PlayerInfo", "getSkin");
        if (skin != null) {
            Object capeAsset = invokeMappedLoose(skin, "net.minecraft.world.entity.player.PlayerSkin", "cape");
            if (capeAsset == null) {
                capeAsset = invokeMappedLoose(skin, "net.minecraft.client.resources.PlayerSkin", "cape");
            }
            if (capeAsset != null) {
                Object loc = invokeMappedLoose(capeAsset, "net.minecraft.core.ClientAsset$Texture", "texturePath");
                if (loc == null) loc = invokePlainNoArg(capeAsset, "texturePath", "id");
                if (isResourceLocation(loc)) return loc;
            }
            Object loc = invokeMappedLoose(skin, "net.minecraft.client.resources.PlayerSkin", "capeTexture");
            if (loc == null) {
                loc = invokeMappedLoose(skin, "net.minecraft.world.entity.player.PlayerSkin", "capeTexture");
            }
            if (isResourceLocation(loc)) return loc;
        }
        Object oldLoc = invokeMappedLoose(info, "net.minecraft.client.multiplayer.PlayerInfo", "getCapeLocation");
        if (isResourceLocation(oldLoc)) return oldLoc;
        return null;
    }

    private static Object createDynamicTexture(String label) throws Exception {
        Class<?> cls = resolveClass("net.minecraft.client.renderer.texture.DynamicTexture");
        if (cls == null) return null;
        for (Constructor<?> c : cls.getDeclaredConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            if (p.length == 4 && p[0] == String.class && p[1] == int.class
                    && p[2] == int.class && p[3] == boolean.class) {
                try {
                    c.setAccessible(true);
                    return c.newInstance(label, 64, 32, true);
                } catch (Throwable ignored) {}
            }
        }
        for (Constructor<?> c : cls.getDeclaredConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            if (p.length == 3 && p[0] == int.class && p[1] == int.class && p[2] == boolean.class) {
                try {
                    c.setAccessible(true);
                    return c.newInstance(64, 32, true);
                } catch (Throwable ignored) {}
            }
        }
        for (Constructor<?> c : cls.getDeclaredConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            if (p.length == 4 && p[0].getName().equals("java.util.function.Supplier")
                    && p[1] == int.class && p[2] == int.class && p[3] == boolean.class) {
                try {
                    c.setAccessible(true);
                    Supplier<String> supplier = () -> label;
                    return c.newInstance(supplier, 64, 32, true);
                } catch (Throwable ignored) {}
            }
        }
        return null;
    }

    private static void applyCapeFrame(CapeAnimation anim, int frameIndex) {
        try {
            Object tm = invokeMappedLoose(anim.minecraft, "net.minecraft.client.Minecraft",
                    "getTextureManager");
            if (tm == null) return;
            Object current = null;
            try {
                current = invokeMappedLoose(tm, "net.minecraft.client.renderer.texture.TextureManager",
                        "getTexture", anim.location);
            } catch (Throwable ignored) {}
            Object dyn = anim.texture;
            if (dyn != null && current != dyn) {
                dyn = null;
            }
            if (dyn == null) {
                dyn = createDynamicTexture("milwhy_cape_" + Integer.toHexString(System.identityHashCode(anim.location)));
                if (dyn == null) return;
                anim.texture = dyn;
            }
            Object pixels = invokeMappedLoose(dyn, "net.minecraft.client.renderer.texture.DynamicTexture",
                    "getPixels");
            if (pixels == null) return;
            Object frame = anim.frames.get(frameIndex);
            if (frame == null) return;
            invokePlain(pixels, "copyFrom", frame);
            invokeMappedLoose(dyn, "net.minecraft.client.renderer.texture.DynamicTexture", "upload");
            if (current != dyn) {
                invokeMappedLoose(tm, "net.minecraft.client.renderer.texture.TextureManager",
                        "register", anim.location, dyn);
            }
            anim.installed = true;
        } catch (Throwable t) {
            anim.installed = false;
            if (anim.warnCount++ < 3) {
                log("animated cape apply failed: " + t);
            }
        }
    }

    private static void tickCapeAnimation(CapeAnimation anim) {
        try {
            long now = System.nanoTime();
            int n = anim.durations.length;
            if (anim.nextFrameAtNanos == 0L) {
                anim.nextFrameAtNanos = now + Math.max(20L, anim.durations[0]) * 1_000_000L;
            }
            int frame = anim.frameIndex;
            boolean changed = false;
            int guard = 0;
            while (now >= anim.nextFrameAtNanos && guard < n * 2) {
                frame = (frame + 1) % n;
                anim.nextFrameAtNanos += Math.max(20L, anim.durations[frame]) * 1_000_000L;
                changed = true;
                guard++;
            }
            if (now >= anim.nextFrameAtNanos) {
                anim.nextFrameAtNanos = now + Math.max(20L, anim.durations[frame]) * 1_000_000L;
            }
            if (frame != anim.frameIndex) {
                anim.frameIndex = frame;
                changed = true;
            }
            if ((changed || !anim.installed)
                    && (changed || now - anim.lastApplyAttemptNanos >= 200_000_000L)) {
                anim.lastApplyAttemptNanos = now;
                final int wanted = anim.frameIndex;
                executeOnClient(anim.minecraft, () -> applyCapeFrame(anim, wanted));
            }
        } catch (Throwable t) {
            if (anim.warnCount++ < 3) {
                log("animated cape tick failed: " + t);
            }
        }
    }

    private static void startCapeAnimation(Object mc, Object location, CapeAnimationData data) {
        synchronized (CAPE_ANIMATIONS) {
            CapeAnimation existing = CAPE_ANIMATIONS.get(location);
            if (existing == null) {
                final CapeAnimation anim = new CapeAnimation(mc, location, data.frames, data.durations);
                CAPE_ANIMATIONS.put(location, anim);
                applyCapeFrame(anim, 0);
                anim.nextFrameAtNanos = System.nanoTime()
                        + Math.max(20L, anim.durations[0]) * 1_000_000L;
                CAPE_POOL.scheduleAtFixedRate(() -> tickCapeAnimation(anim),
                        10L, 10L, TimeUnit.MILLISECONDS);
                log("animated cape started frames=" + data.frames.size() + " at " + location);
                return;
            }
        }
        for (Object img : data.frames) {
            closeNativeImage(img);
        }
    }

    private static HttpURLConnection openUrl(String url) throws Exception {
        HttpURLConnection conn = (HttpURLConnection) new URL(url).openConnection();
        conn.setConnectTimeout(5_000);
        conn.setReadTimeout(8_000);
        conn.setInstanceFollowRedirects(true);
        conn.setRequestProperty("User-Agent", "MilwhyLauncher/0.1");
        return conn;
    }

    private static byte[] httpBytes(HttpURLConnection conn) throws Exception {
        try (InputStream in = conn.getInputStream()) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
                if (out.size() > 1024 * 1024) {
                    throw new IllegalStateException("texture too large");
                }
            }
            return out.toByteArray();
        }
    }

    private static Object readNativeImage(Class<?> niClass, byte[] png) throws Exception {
        Method read = null;
        try {
            read = niClass.getMethod("read", InputStream.class);
        } catch (NoSuchMethodException ignored) {}
        if (read != null) {
            return read.invoke(null, new java.io.ByteArrayInputStream(png));
        }
        try {
            read = niClass.getMethod("read", byte[].class);
        } catch (NoSuchMethodException ignored) {}
        if (read != null) {
            return read.invoke(null, (Object) png);
        }
        read = niClass.getMethod("read", java.nio.ByteBuffer.class);
        return read.invoke(null, java.nio.ByteBuffer.wrap(png));
    }

    private static void closeNativeImage(Object image) {
        if (image == null) return;
        try {
            invokePlain(image, "close");
        } catch (Throwable ignored) {}
    }

    /** Minimal JSON parser, enough for the Yggdrasil profile response. */
    private static final class JsonParser {
        private final String s;
        private int pos;

        JsonParser(String s) {
            this.s = s;
        }

        Object parse() {
            skipWs();
            return value();
        }

        private void skipWs() {
            while (pos < s.length()) {
                char c = s.charAt(pos);
                if (c == ' ' || c == '\n' || c == '\r' || c == '\t') {
                    pos++;
                } else {
                    break;
                }
            }
        }

        private Object value() {
            skipWs();
            if (pos >= s.length()) {
                return null;
            }
            char c = s.charAt(pos);
            if (c == '{') {
                return object();
            }
            if (c == '[') {
                return array();
            }
            if (c == '"') {
                return string();
            }
            if (c == 't' && s.startsWith("true", pos)) {
                pos += 4;
                return Boolean.TRUE;
            }
            if (c == 'f' && s.startsWith("false", pos)) {
                pos += 5;
                return Boolean.FALSE;
            }
            if (c == 'n' && s.startsWith("null", pos)) {
                pos += 4;
                return null;
            }
            return number();
        }

        private Map<String, Object> object() {
            Map<String, Object> map = new LinkedHashMap<>();
            pos++;
            skipWs();
            if (pos < s.length() && s.charAt(pos) == '}') {
                pos++;
                return map;
            }
            while (pos < s.length()) {
                skipWs();
                String key = string();
                skipWs();
                if (pos < s.length() && s.charAt(pos) == ':') {
                    pos++;
                }
                map.put(key, value());
                skipWs();
                if (pos < s.length() && s.charAt(pos) == ',') {
                    pos++;
                    continue;
                }
                if (pos < s.length() && s.charAt(pos) == '}') {
                    pos++;
                }
                break;
            }
            return map;
        }

        private List<Object> array() {
            List<Object> list = new ArrayList<>();
            pos++;
            skipWs();
            if (pos < s.length() && s.charAt(pos) == ']') {
                pos++;
                return list;
            }
            while (pos < s.length()) {
                list.add(value());
                skipWs();
                if (pos < s.length() && s.charAt(pos) == ',') {
                    pos++;
                    continue;
                }
                if (pos < s.length() && s.charAt(pos) == ']') {
                    pos++;
                }
                break;
            }
            return list;
        }

        private String string() {
            StringBuilder sb = new StringBuilder();
            if (pos < s.length() && s.charAt(pos) == '"') {
                pos++;
            }
            while (pos < s.length()) {
                char c = s.charAt(pos++);
                if (c == '"') {
                    break;
                }
                if (c == '\\' && pos < s.length()) {
                    char e = s.charAt(pos++);
                    switch (e) {
                        case 'n': sb.append('\n'); break;
                        case 'r': sb.append('\r'); break;
                        case 't': sb.append('\t'); break;
                        case 'b': sb.append('\b'); break;
                        case 'f': sb.append('\f'); break;
                        case 'u':
                            if (pos + 4 <= s.length()) {
                                try {
                                    sb.append((char) Integer.parseInt(
                                            s.substring(pos, pos + 4), 16));
                                } catch (NumberFormatException ignored) {}
                                pos += 4;
                            }
                            break;
                        default: sb.append(e); break;
                    }
                } else {
                    sb.append(c);
                }
            }
            return sb.toString();
        }

        private Object number() {
            int start = pos;
            while (pos < s.length()) {
                char c = s.charAt(pos);
                if ((c >= '0' && c <= '9') || c == '-' || c == '+' || c == '.'
                        || c == 'e' || c == 'E') {
                    pos++;
                } else {
                    break;
                }
            }
            return s.substring(start, pos);
        }
    }
}

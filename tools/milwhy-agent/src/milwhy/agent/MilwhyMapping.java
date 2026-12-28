package milwhy.agent;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Minimal parser for Mojang client mappings (client.txt), optional Fabric
 * intermediary mappings (mappings/mappings.tiny) and Forge MCPConfig mappings
 * (config/joined.tsrg or legacy joined.srg). When no mappings are available
 * (unobfuscated versions) every lookup is an identity mapping.
 */
public final class MilwhyMapping {
    static final class MethodInfo {
        final String deobfDesc;
        final String obfName;
        final String obfDesc;

        MethodInfo(String deobfDesc, String obfName, String obfDesc) {
            this.deobfDesc = deobfDesc;
            this.obfName = obfName;
            this.obfDesc = obfDesc;
        }
    }

    private static volatile MilwhyMapping instance = new MilwhyMapping();

    // deobf class (dotted) -> official obfuscated class (dotted)
    private final Map<String, String> classes = new HashMap<>();
    private final Map<String, Map<String, List<MethodInfo>>> methods = new HashMap<>();
    private final Map<String, Map<String, String>> fields = new HashMap<>();

    // Runtime class names for Forge legacy/MCP style mappings (deobf -> runtime).
    private final Map<String, String> runtimeClasses = new HashMap<>();
    // True when runtime classes use Mojang names (Forge 1.17+, NeoForge 1.20.5+).
    private boolean nativeRuntime;

    // Forge/NeoForge platform mappings, keyed by official obfuscated names.
    private final Map<String, String> platformClasses = new HashMap<>();
    private final Map<String, String> platformMethods = new HashMap<>();
    private final Map<String, String> platformFields = new HashMap<>();
    private boolean platformV2;
    private boolean platformApplied;

    // Obfuscated (official) -> intermediary/hashed, loaded from Fabric/Quilt jars.
    private final Map<String, String> interClasses = new HashMap<>();
    private final Map<String, String[]> interMethods = new HashMap<>();
    private final Map<String, String> interFields = new HashMap<>();
    private boolean intermediaryApplied;

    private MilwhyMapping() {}

    static MilwhyMapping get() {
        return instance;
    }

    public static void load(String path) {
        if (path == null || path.trim().isEmpty()) {
            return;
        }
        try {
            MilwhyMapping parsed = parse(
                    new String(Files.readAllBytes(Paths.get(path.trim())), StandardCharsets.UTF_8));
            instance = parsed;
            MilwhyHook.log("mappings loaded: " + path + " classes=" + parsed.classes.size());
        } catch (Throwable t) {
            MilwhyHook.log("mappings load failed: " + t);
        }
    }

    public static void loadIntermediaryFromClasspath() {
        try {
            String explicit = System.getProperty("milwhy.intermediary");
            if (explicit != null && !explicit.trim().isEmpty()) {
                String text = readMappingsFile(new File(explicit.trim()));
                if (text != null && !text.isEmpty() && instance.loadIntermediary(text)) {
                    MilwhyHook.log("intermediary loaded from property");
                    return;
                }
            }
            String cp = System.getProperty("java.class.path", "");
            String target = targetNamespace();
            String[] entries = cp.split(File.pathSeparator);
            // Prefer a jar named after the target namespace (Quilt ships both
            // hashed and intermediary jars, and hashed has no intermediary names).
            if (tryLoadIntermediaryJars(entries, target, true)) {
                return;
            }
            tryLoadIntermediaryJars(entries, target, false);
        } catch (Throwable t) {
            MilwhyHook.log("intermediary load failed: " + t);
        }
    }

    private static String targetNamespace() {
        String target = System.getProperty("milwhy.target_namespace");
        if (target == null || target.trim().isEmpty()) {
            target = System.getProperty("loader.experimental.minecraft.targetNamespace");
        }
        if (target == null || target.trim().isEmpty()) {
            target = "intermediary";
        }
        return target.trim();
    }

    private static boolean tryLoadIntermediaryJars(String[] entries, String target,
                                                   boolean matchName) {
        String needle = target.toLowerCase();
        for (String entry : entries) {
            if (entry == null || entry.trim().isEmpty()) {
                continue;
            }
            File f = new File(entry);
            if (!f.isFile() || !f.getName().endsWith(".jar")) {
                continue;
            }
            if (matchName && !f.getName().toLowerCase().contains(needle)) {
                continue;
            }
            String text = readTinyFromJar(f);
            if (text != null && !text.isEmpty() && instance.loadIntermediary(text)) {
                MilwhyHook.log("intermediary loaded from " + f.getName());
                return true;
            }
        }
        return false;
    }

    public static boolean loadPlatform(String path) {
        if (path == null || path.trim().isEmpty()) {
            return false;
        }
        try {
            String text = readPlatformText(new File(path.trim()));
            if (text == null || text.isEmpty()) {
                MilwhyHook.log("platform mappings missing: " + path);
                return false;
            }
            if (instance.parsePlatform(text)) {
                instance.applyPlatform();
                MilwhyHook.log("platform mappings loaded: " + path
                        + " v2=" + instance.platformV2
                        + " methods=" + instance.platformMethods.size()
                        + " fields=" + instance.platformFields.size());
                return instance.platformApplied;
            }
        } catch (Throwable t) {
            MilwhyHook.log("platform mappings failed: " + t);
        }
        return false;
    }

    /** NeoForge >=1.20.5 and Forge/NeoForge >=26 run with Mojang class/member names. */
    public static void enableNativeRuntime() {
        instance.applyNativeRuntime();
    }

    private void applyNativeRuntime() {
        nativeRuntime = true;
        for (Map.Entry<String, Map<String, List<MethodInfo>>> ce : methods.entrySet()) {
            for (Map.Entry<String, List<MethodInfo>> me : ce.getValue().entrySet()) {
                String deobfName = me.getKey();
                List<MethodInfo> list = me.getValue();
                for (int i = 0; i < list.size(); i++) {
                    MethodInfo info = list.get(i);
                    list.set(i, new MethodInfo(
                            info.deobfDesc,
                            deobfName,
                            identityDescriptor(info.deobfDesc)));
                }
            }
        }
        for (Map<String, String> byName : fields.values()) {
            for (Map.Entry<String, String> fe : byName.entrySet()) {
                fe.setValue(fe.getKey());
            }
        }
    }

    private static String readPlatformText(File file) {
        try {
            if (!file.isFile()) {
                return null;
            }
            String name = file.getName();
            if (name.endsWith(".jar") || name.endsWith(".zip")) {
                return readZipEntry(file, new String[]{"config/joined.tsrg", "joined.tsrg"});
            }
            return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        } catch (Throwable t) {
            return null;
        }
    }

    private static String readMappingsFile(File file) {
        try {
            if (!file.isFile()) {
                return null;
            }
            if (file.getName().endsWith(".jar") || file.getName().endsWith(".zip")) {
                return readTinyFromJar(file);
            }
            return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        } catch (Throwable t) {
            return null;
        }
    }

    private static String readTinyFromJar(File jar) {
        return readZipEntry(jar, new String[]{"mappings/mappings.tiny"});
    }

    private static String readZipEntry(File jar, String[] names) {
        ZipFile zip = null;
        try {
            zip = new ZipFile(jar);
            for (String wanted : names) {
                ZipEntry entry = zip.getEntry(wanted);
                if (entry == null) {
                    continue;
                }
                InputStream in = zip.getInputStream(entry);
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) != -1) {
                    out.write(buf, 0, n);
                    if (out.size() > 64 * 1024 * 1024) {
                        break;
                    }
                }
                in.close();
                return new String(out.toByteArray(), StandardCharsets.UTF_8);
            }
            return null;
        } catch (Throwable t) {
            return null;
        } finally {
            if (zip != null) {
                try {
                    zip.close();
                } catch (IOException ignored) {}
            }
        }
    }

    private static MilwhyMapping parse(String text) {
        MilwhyMapping m = new MilwhyMapping();
        String currentClass = null;
        for (String raw : text.split("\n")) {
            String line = raw.endsWith("\r") ? raw.substring(0, raw.length() - 1) : raw;
            if (line.trim().isEmpty() || line.startsWith("#")) {
                continue;
            }
            int arrow = line.lastIndexOf(" -> ");
            if (arrow < 0) {
                continue;
            }
            String left = line.substring(0, arrow);
            String right = line.substring(arrow + 4).trim();
            if (!line.startsWith(" ")) {
                if (right.endsWith(":")) {
                    right = right.substring(0, right.length() - 1);
                }
                currentClass = left.trim();
                m.classes.put(currentClass, right);
                continue;
            }
            if (currentClass == null) {
                continue;
            }
            String trimmed = left.trim();
            int open = trimmed.indexOf('(');
            if (open >= 0) {
                m.addMethod(currentClass, trimmed, right);
            } else {
                int space = trimmed.lastIndexOf(' ');
                if (space > 0) {
                    String fieldName = trimmed.substring(space + 1);
                    m.fields.computeIfAbsent(currentClass, k -> new HashMap<>())
                            .put(fieldName, right);
                }
            }
        }
        // Resolve obfuscated descriptors in a second pass: referenced classes
        // may appear later in the mappings file than the owner class.
        for (Map<String, List<MethodInfo>> byName : m.methods.values()) {
            for (List<MethodInfo> list : byName.values()) {
                for (int i = 0; i < list.size(); i++) {
                    MethodInfo info = list.get(i);
                    list.set(i, new MethodInfo(info.deobfDesc, info.obfName,
                            m.mapDescriptor(info.deobfDesc)));
                }
            }
        }
        return m;
    }

    private static String normClass(String name) {
        return name.replace('/', '.');
    }

    private boolean loadIntermediary(String text) {
        String[] lines = text.split("\n");
        if (lines.length < 2) {
            return false;
        }
        String first = lines[0].endsWith("\r")
                ? lines[0].substring(0, lines[0].length() - 1) : lines[0];
        String[] ht = first.split("\t");
        boolean v2 = ht.length > 0 && ht[0].equals("tiny");
        List<String> namespaces = new ArrayList<>();
        if (v2) {
            for (int i = 3; i < ht.length; i++) {
                namespaces.add(ht[i]);
            }
        } else {
            for (int i = 1; i < ht.length; i++) {
                namespaces.add(ht[i]);
            }
        }
        String target = targetNamespace();
        if (!"official".equals(!namespaces.isEmpty() ? namespaces.get(0) : "")
                || !namespaces.contains(target)) {
            return false;
        }

        int officialIdx = namespaces.indexOf("official");
        int interIdx = namespaces.indexOf(target);
        int nsCount = namespaces.size();
        if (officialIdx < 0 || interIdx < 0) {
            return false;
        }

        Map<String, String> newClasses = new HashMap<>();
        List<String[]> rawMethods = new ArrayList<>();
        List<String[]> rawFields = new ArrayList<>();

        String curOfficialClass = null;
        for (int li = 1; li < lines.length; li++) {
            String raw = lines[li];
            if (raw.endsWith("\r")) {
                raw = raw.substring(0, raw.length() - 1);
            }
            if (raw.isEmpty()) {
                continue;
            }
            if (!v2) {
                String[] t = raw.split("\t");
                if (t.length < 3) {
                    t = raw.trim().split("\\s+");
                }
                if (t[0].equals("CLASS") && t.length >= 3) {
                    newClasses.put(normClass(t[1]), normClass(t[2]));
                } else if (t[0].equals("METHOD") && t.length >= 5) {
                    rawMethods.add(new String[]{normClass(t[1]), t[2], t[3], t[4]});
                } else if (t[0].equals("FIELD") && t.length >= 5) {
                    rawFields.add(new String[]{normClass(t[1]), t[3], t[4]});
                }
                continue;
            }
            // tiny v2
            int tabs = 0;
            while (tabs < raw.length() && raw.charAt(tabs) == '\t') {
                tabs++;
            }
            if (tabs == 0) {
                String[] t = raw.split("\t");
                if (t.length >= 1 && t[0].equals("c")) {
                    String off = t.length > 1 + officialIdx ? t[1 + officialIdx] : null;
                    String inter = t.length > 1 + interIdx ? t[1 + interIdx] : null;
                    curOfficialClass = off == null ? null : normClass(off);
                    if (curOfficialClass != null && inter != null) {
                        newClasses.put(curOfficialClass, normClass(inter));
                    }
                }
            } else if (tabs == 1 && curOfficialClass != null) {
                String body = raw.substring(1);
                String[] t = body.split("\t");
                if (t.length >= 2 + nsCount) {
                    String desc = t[1];
                    String offName = t[2 + officialIdx];
                    String interName = t[2 + interIdx];
                    if (t[0].equals("m")) {
                        rawMethods.add(new String[]{curOfficialClass, desc, offName, interName});
                    } else if (t[0].equals("f")) {
                        rawFields.add(new String[]{curOfficialClass, offName, interName});
                    }
                }
            }
        }

        interClasses.clear();
        interClasses.putAll(newClasses);
        interMethods.clear();
        for (String[] m : rawMethods) {
            String desc = m[1];
            String interDesc = mapDescWith(desc, newClasses);
            interMethods.put(classKey(m[0], m[2], desc), new String[]{m[3], interDesc});
        }
        interFields.clear();
        for (String[] f : rawFields) {
            interFields.put(classKey(f[0], f[1], null), f[2]);
        }
        applyIntermediary();
        return true;
    }

    private static String classKey(String owner, String name, String desc) {
        return owner + "#" + name + (desc == null ? "" : "#" + desc);
    }

    private void applyIntermediary() {
        if (interClasses.isEmpty() && interMethods.isEmpty() && interFields.isEmpty()) {
            return;
        }
        if (intermediaryApplied) {
            return;
        }
        intermediaryApplied = true;
        for (Map.Entry<String, Map<String, List<MethodInfo>>> ce : methods.entrySet()) {
            String obfOwner = classes.get(ce.getKey());
            if (obfOwner == null) {
                obfOwner = ce.getKey();
            }
            for (List<MethodInfo> list : ce.getValue().values()) {
                for (int i = 0; i < list.size(); i++) {
                    MethodInfo info = list.get(i);
                    String[] mapped = interMethods.get(
                            classKey(normClass(obfOwner), info.obfName, info.obfDesc));
                    String name = mapped != null ? mapped[0] : info.obfName;
                    String desc = mapped != null ? mapped[1]
                            : mapDescWith(info.obfDesc, interClasses);
                    list.set(i, new MethodInfo(info.deobfDesc, name, desc));
                }
            }
        }
        for (Map.Entry<String, Map<String, String>> ce : fields.entrySet()) {
            String obfOwner = classes.get(ce.getKey());
            if (obfOwner == null) {
                obfOwner = ce.getKey();
            }
            for (Map.Entry<String, String> fe : ce.getValue().entrySet()) {
                String mapped = interFields.get(
                        classKey(normClass(obfOwner), fe.getValue(), null));
                if (mapped != null) {
                    fe.setValue(mapped);
                }
            }
        }
    }

    private boolean parsePlatform(String text) {
        String[] lines = text.split("\n");
        String first = null;
        for (String raw : lines) {
            String line = raw.endsWith("\r") ? raw.substring(0, raw.length() - 1) : raw;
            if (!line.trim().isEmpty()) {
                first = line;
                break;
            }
        }
        if (first == null) {
            return false;
        }
        platformV2 = first.trim().startsWith("tsrg2");
        platformClasses.clear();
        platformMethods.clear();
        platformFields.clear();
        String owner = null;
        for (String raw : lines) {
            String line = raw.endsWith("\r") ? raw.substring(0, raw.length() - 1) : raw;
            if (line.trim().isEmpty() || line.startsWith("#")
                    || line.trim().equals("tsrg") || line.trim().startsWith("tsrg2")) {
                continue;
            }
            if (line.startsWith("\t\t")) {
                continue;
            }
            if (line.startsWith("\t")) {
                if (owner == null) {
                    continue;
                }
                String body = line.substring(1).trim();
                String[] t = body.split("\\s+");
                boolean isStatic = t.length > 0 && "static".equals(t[0]);
                int base = isStatic ? 1 : 0;
                if (platformV2) {
                    if (t.length >= base + 4 && t[base + 1].startsWith("(")) {
                        platformMethods.put(
                                classKey(owner, t[base], t[base + 1]), t[base + 2]);
                    } else if (t.length >= base + 3
                            && !t[base].startsWith("<")) {
                        platformFields.put(classKey(owner, t[base], null), t[base + 1]);
                    }
                } else {
                    if (t.length >= base + 3 && t[base + 1].startsWith("(")) {
                        platformMethods.put(
                                classKey(owner, t[base], t[base + 1]), t[base + 2]);
                    } else if (t.length >= base + 2
                            && !t[base].startsWith("<")) {
                        platformFields.put(classKey(owner, t[base], null), t[base + 1]);
                    }
                }
                continue;
            }
            String[] t = line.trim().split("\\s+");
            if (t.length == 0) {
                continue;
            }
            owner = normClass(t[0]);
            if (!platformV2 && t.length >= 2) {
                platformClasses.put(owner, normClass(t[1]));
            }
        }
        return !platformMethods.isEmpty() || !platformFields.isEmpty()
                || !platformClasses.isEmpty();
    }

    private void applyPlatform() {
        if (platformApplied) {
            return;
        }
        if (classes.isEmpty()) {
            MilwhyHook.log("platform mappings skipped: no Mojang mappings");
            return;
        }
        if (platformMethods.isEmpty() && platformFields.isEmpty()
                && platformClasses.isEmpty()) {
            return;
        }
        platformApplied = true;
        Map<String, String> runtimeByObf = new HashMap<>();
        if (platformV2) {
            // Forge 1.17+ / NeoForge <= 1.20.4: Mojang class names + SRG members.
            nativeRuntime = true;
            for (Map.Entry<String, String> ce : classes.entrySet()) {
                runtimeByObf.put(normClass(ce.getValue()), ce.getKey());
            }
        } else {
            // Forge <= 1.16.5: MCP class names + legacy SRG members.
            for (Map.Entry<String, String> ce : classes.entrySet()) {
                String obf = normClass(ce.getValue());
                String runtime = platformClasses.get(obf);
                if (runtime != null) {
                    runtimeClasses.put(ce.getKey(), runtime);
                    runtimeByObf.put(obf, runtime);
                }
            }
        }
        for (Map.Entry<String, String> ce : classes.entrySet()) {
            String obfOwner = normClass(ce.getValue());
            Map<String, List<MethodInfo>> byName = methods.get(ce.getKey());
            if (byName != null) {
                for (List<MethodInfo> list : byName.values()) {
                    for (int i = 0; i < list.size(); i++) {
                        MethodInfo info = list.get(i);
                        String mapped = platformMethods.get(
                                classKey(obfOwner, info.obfName, info.obfDesc));
                        String runtimeName = mapped != null ? mapped : info.obfName;
                        String runtimeDesc = mapDescWith(info.obfDesc, runtimeByObf);
                        list.set(i, new MethodInfo(info.deobfDesc, runtimeName, runtimeDesc));
                    }
                }
            }
            Map<String, String> fieldMap = fields.get(ce.getKey());
            if (fieldMap != null) {
                for (Map.Entry<String, String> fe : fieldMap.entrySet()) {
                    String mapped = platformFields.get(
                            classKey(obfOwner, fe.getValue(), null));
                    if (mapped != null) {
                        fe.setValue(mapped);
                    }
                }
            }
        }
    }

    private void addMethod(String deobfClass, String left, String obfName) {
        int open = left.indexOf('(');
        int close = left.lastIndexOf(')');
        if (open < 0 || close < open) {
            return;
        }
        String before = left.substring(0, open).trim();
        int space = before.lastIndexOf(' ');
        if (space < 0) {
            return;
        }
        String name = before.substring(space + 1);
        String retAndPrefix = before.substring(0, space).trim();
        // Strip "start:end:" line-number prefix.
        if (!retAndPrefix.isEmpty() && Character.isDigit(retAndPrefix.charAt(0))) {
            int c1 = retAndPrefix.indexOf(':');
            int c2 = c1 >= 0 ? retAndPrefix.indexOf(':', c1 + 1) : -1;
            if (c2 >= 0) {
                retAndPrefix = retAndPrefix.substring(c2 + 1).trim();
            }
        }
        String args = left.substring(open + 1, close);
        StringBuilder desc = new StringBuilder("(");
        if (!args.trim().isEmpty()) {
            for (String arg : args.split(",")) {
                desc.append(typeDescriptor(arg.trim()));
            }
        }
        desc.append(')').append(typeDescriptor(retAndPrefix));
        String deobfDesc = desc.toString();
        MethodInfo info = new MethodInfo(deobfDesc, obfName, mapDescriptor(deobfDesc));
        methods.computeIfAbsent(deobfClass, k -> new HashMap<>())
                .computeIfAbsent(name, k -> new ArrayList<>())
                .add(info);
    }

    private static String typeDescriptor(String type) {
        String t = type.trim();
        int dims = 0;
        while (t.endsWith("[]")) {
            dims++;
            t = t.substring(0, t.length() - 2).trim();
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < dims; i++) {
            sb.append('[');
        }
        switch (t) {
            case "void": sb.append('V'); break;
            case "boolean": sb.append('Z'); break;
            case "byte": sb.append('B'); break;
            case "char": sb.append('C'); break;
            case "short": sb.append('S'); break;
            case "int": sb.append('I'); break;
            case "long": sb.append('J'); break;
            case "float": sb.append('F'); break;
            case "double": sb.append('D'); break;
            default:
                sb.append('L').append(t.replace('.', '/')).append(';');
                break;
        }
        return sb.toString();
    }

    String obfClass(String deobf) {
        if (nativeRuntime) {
            return deobf;
        }
        if (!runtimeClasses.isEmpty()) {
            String runtime = runtimeClasses.get(deobf);
            if (runtime != null) {
                return runtime;
            }
            if (!classes.containsKey(deobf)) {
                return deobf;
            }
        }
        String obf = classes.get(deobf);
        if (obf == null) {
            obf = deobf;
        }
        if (!interClasses.isEmpty()) {
            String inter = interClasses.get(normClass(obf));
            if (inter != null) {
                return inter;
            }
        }
        return obf;
    }

    String mapDescriptor(String desc) {
        StringBuilder out = new StringBuilder();
        int i = 0;
        while (i < desc.length()) {
            char c = desc.charAt(i);
            if (c == 'L') {
                int end = desc.indexOf(';', i);
                if (end < 0) {
                    out.append(desc.substring(i));
                    break;
                }
                String internal = desc.substring(i + 1, end).replace('/', '.');
                out.append('L').append(obfClass(internal).replace('.', '/')).append(';');
                i = end + 1;
            } else {
                out.append(c);
                i++;
            }
        }
        return out.toString();
    }

    private static String mapDescWith(String desc, Map<String, String> classMap) {
        StringBuilder out = new StringBuilder();
        int i = 0;
        while (i < desc.length()) {
            char c = desc.charAt(i);
            if (c == 'L') {
                int end = desc.indexOf(';', i);
                if (end < 0) {
                    out.append(desc.substring(i));
                    break;
                }
                String internal = desc.substring(i + 1, end).replace('/', '.');
                String mapped = classMap.get(internal);
                if (mapped == null) {
                    mapped = internal;
                }
                out.append('L').append(mapped.replace('.', '/')).append(';');
                i = end + 1;
            } else {
                out.append(c);
                i++;
            }
        }
        return out.toString();
    }

    private String identityDescriptor(String deobfDesc) {
        return deobfDesc;
    }

    MethodInfo method(String deobfClass, String deobfName, String deobfDesc) {
        Map<String, List<MethodInfo>> byName = methods.get(deobfClass);
        if (byName != null) {
            List<MethodInfo> list = byName.get(deobfName);
            if (list != null) {
                for (MethodInfo info : list) {
                    if (info.deobfDesc.equals(deobfDesc)) {
                        return info;
                    }
                }
                if (list.size() == 1 && deobfDesc == null) {
                    return list.get(0);
                }
            }
        }
        // Identity fallback is useful for unobfuscated versions and for
        // methods that Mojang's mapping file omits (e.g. some interface statics).
        if (deobfName == null || deobfDesc == null) {
            return null;
        }
        return new MethodInfo(deobfDesc, deobfName, identityDescriptor(deobfDesc));
    }

    List<MethodInfo> methodCandidates(String deobfClass, String deobfName) {
        Map<String, List<MethodInfo>> byName = methods.get(deobfClass);
        if (byName == null) {
            return Collections.emptyList();
        }
        List<MethodInfo> list = byName.get(deobfName);
        return list == null ? Collections.emptyList() : list;
    }

    String field(String deobfClass, String deobfField) {
        Map<String, String> byName = fields.get(deobfClass);
        if (byName != null) {
            String obf = byName.get(deobfField);
            if (obf != null) {
                return obf;
            }
        }
        return deobfField;
    }
}

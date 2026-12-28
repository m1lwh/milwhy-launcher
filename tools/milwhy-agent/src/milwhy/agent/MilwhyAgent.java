package milwhy.agent;

import java.io.File;
import java.lang.instrument.Instrumentation;
import java.net.URL;
import java.util.jar.JarFile;

/** Java agent entry point. The API root is passed after '=' in -javaagent. */
public final class MilwhyAgent {
    // Kept open for the lifetime of the JVM: it is the agent's bootstrap search path.
    private static JarFile bootstrapJar;

    private MilwhyAgent() {}

    public static void premain(String args, Instrumentation inst) {
        exposeClassesToGameLoaders(inst);
        String base = args == null ? "" : args.trim();
        if (base.isEmpty()) {
            base = "https://milwhy-launcher-api.onrender.com";
        }
        if (!base.startsWith("http://") && !base.startsWith("https://")) {
            base = "https://" + base;
        }
        while (base.endsWith("/")) {
            base = base.substring(0, base.length() - 1);
        }
        MilwhyHook.setApiBase(base);
        MilwhyMapping.load(System.getProperty("milwhy.mappings"));
        String mode = trim(System.getProperty("milwhy.mode"));
        String platform = trim(System.getProperty("milwhy.platform"));
        if ("native".equalsIgnoreCase(mode)) {
            MilwhyMapping.enableNativeRuntime();
        } else if (!platform.isEmpty()) {
            MilwhyMapping.loadPlatform(platform);
        } else if ("intermediary".equalsIgnoreCase(mode)) {
            MilwhyMapping.loadIntermediaryFromClasspath();
        }
        inst.addTransformer(new MilwhyTransformer(), false);
    }

    /**
     * Forge/NeoForge put Minecraft classes in module layers whose class loaders
     * only delegate to the platform (and bootstrap) loader. Appending the agent
     * jar to the bootstrap search path makes MilwhyHook/MilwhyTabHook resolvable
     * from transformed game bytecode on every loader (Fabric/Quilt too).
     */
    private static void exposeClassesToGameLoaders(Instrumentation inst) {
        try {
            URL location = MilwhyAgent.class.getProtectionDomain().getCodeSource().getLocation();
            if (location == null) {
                return;
            }
            File jar = new File(location.toURI());
            if (jar.isFile()) {
                bootstrapJar = new JarFile(jar);
                inst.appendToBootstrapClassLoaderSearch(bootstrapJar);
            }
        } catch (Throwable ignored) {}
    }

    private static String trim(String value) {
        return value == null ? "" : value.trim();
    }
}

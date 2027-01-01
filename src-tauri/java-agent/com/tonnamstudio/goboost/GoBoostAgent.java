package com.tonnamstudio.goboost;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URI;
import java.security.CodeSource;
import java.security.ProtectionDomain;
import java.util.jar.JarFile;

/**
 * GoLauncher GoBoost Hyper-Engine v2 (Java 8 - Java 25+ compatible, zero external dependencies).
 *
 * 1. Loads goboost-native.dll inside javaw.exe:
 *    - Exports NvOptimusEnablement & AmdPowerXpressRequestHighPerformance for legacy/modern laptops
 *    - Disables Windows 11 EcoQoS Execution Throttling AND Per-Process IgnoreTimerResolution (0x5)
 *    - Locks per-process 0.5ms (desktop) / 1.0ms (2C/4T laptop) NT kernel timer inside javaw.exe
 *    - Enrolls Minecraft's Render Thread directly into Windows NT Kernel MMCSS ("Games" Critical/High,
 *      kernel priority 23-25) & configures DirectFlip DWM zero-copy scanout on the GLFW HWND!
 * 2. Activates JOML FastMath + 64KB L1/L2-cache-resident SinLookup table + Unsafe UBO transfers,
 *    Netty leak-check removal, Log4j2 garbage-free thread-locals, and LWJGL NoChecks.
 * 3. Deep in-memory JVM Spec §4.1 bytecode surgery (0 files modified on disk, 0 mods added):
 *    - Eliminates GL11/GL11C.glGetError() CPU<->GPU command-queue flush stalls
 *    - Eliminates AL10.alGetError() / ALC10.alcGetError() / OpenAlUtil audio mutex lock stalls
 *    - Eliminates GL43/GL43C/KHRDebug/EXTDebug* JNI debug label/group string marshaling
 *    - Eliminates 45+ LWJGL Checks.check*() bounds/null-termination runtime branches & Checks.check(long)
 *    - Eliminates Blaze3D GlCommandEncoder.validateDraw() & GlBuffer.checkCanBeUsed() per-draw overhead
 *    - Transparently upgrades GLFW OpenGL context creation to hardware GL_KHR_no_error
 *      (GLFW_CONTEXT_NO_ERROR = 1) with automatic crash-proof fallback for legacy OpenGL 2.1 GPUs!
 */
public final class GoBoostAgent {
    private static final int GLFW_CONTEXT_NO_ERROR = 0x0002200A;

    private static volatile boolean perfMode = false;
    private static volatile boolean lowCore = false;
    private static volatile boolean nativeLoaded = false;

    private static final ThreadLocal<Boolean> THREAD_MMCSS_ENROLLED = new ThreadLocal<Boolean>();

    // Cached fast MethodHandle for GLFW.glfwMakeContextCurrent
    private static volatile Class<?> cachedGlfwClass;
    private static volatile MethodHandle cachedInvokePV;
    private static volatile long cachedFnMakeCurrent;

    // Native C functions implemented in goboost-native.dll
    private static native void nativeInitProcess(boolean perfMode, boolean lowCore);
    public static native int nativeBoostCurrentThread(boolean perfMode, int role);
    public static native void nativeOptimizeWindow();

    public static void premain(String agentArgs, Instrumentation inst) {
        String args = agentArgs == null ? "" : agentArgs.toLowerCase();
        perfMode = args.contains("perf");
        lowCore = args.contains("lowcore") || Runtime.getRuntime().availableProcessors() <= 4;
        boolean patchBytecode = !args.contains("nopatch");

        // Ensure GoBoostAgent is visible to all child classloaders (Knot/Forge) if not already on bootclasspath
        if (inst != null && GoBoostAgent.class.getClassLoader() != null) {
            // Instantiate inner classes BEFORE appending to bootstrap search so they stay in the same loader,
            // or better: GoLauncher passes -Xbootclasspath/a:<goboost-agent.jar> so classLoader is already null!
            HyperBytecodeTransformer transformer = patchBytecode ? new HyperBytecodeTransformer() : null;
            applyFastSystemProperties();
            loadNativeBoostLibrary();
            if (transformer != null) {
                inst.addTransformer(transformer, false);
            }
            startThreadPriorityGovernor();
            return;
        }

        applyFastSystemProperties();
        loadNativeBoostLibrary();

        if (patchBytecode && inst != null) {
            inst.addTransformer(new HyperBytecodeTransformer(), false);
        }

        startThreadPriorityGovernor();
    }

    private static void appendSelfToBootstrapSearch(Instrumentation inst) {
        try {
            ProtectionDomain pd = GoBoostAgent.class.getProtectionDomain();
            if (pd == null) return;
            CodeSource cs = pd.getCodeSource();
            if (cs == null || cs.getLocation() == null) return;
            URI uri = cs.getLocation().toURI();
            File f = new File(uri);
            if (f.isFile() && f.getName().endsWith(".jar")) {
                inst.appendToBootstrapClassLoaderSearch(new JarFile(f));
            }
        } catch (Throwable ignored) {
        }
    }

    private static void loadNativeBoostLibrary() {
        try {
            String dllPath = System.getProperty("goboost.native.dll");
            if (dllPath != null && !dllPath.isEmpty()) {
                File dll = new File(dllPath);
                if (dll.isFile()) {
                    System.load(dll.getAbsolutePath());
                    nativeLoaded = true;
                    nativeInitProcess(perfMode, lowCore);
                }
            }
        } catch (Throwable ignored) {
            nativeLoaded = false;
        }
    }

    private static void setIfAbsent(String key, String value) {
        if (System.getProperty(key) == null) {
            System.setProperty(key, value);
        }
    }

    private static void applyFastSystemProperties() {
        // LWJGL zero-overhead fast paths
        setIfAbsent("org.lwjgl.util.NoChecks", "true");
        setIfAbsent("org.lwjgl.util.Debug", "false");
        setIfAbsent("org.lwjgl.util.DebugLoader", "false");
        setIfAbsent("org.lwjgl.util.DebugAllocator", "false");
        setIfAbsent("org.lwjgl.util.DebugStack", "false");
        setIfAbsent("org.lwjgl.util.DebugFunctions", "false");

        // JOML 3D Matrix / Quaternion / Frustum Fast-Math + 64KB Cache-Resident Trig Lookup + Unsafe UBOs
        setIfAbsent("joml.fastmath", "true");
        setIfAbsent("joml.sinLookup", "true");
        setIfAbsent("joml.sinLookup.bits", "14");
        setIfAbsent("joml.nounsafe", "false");

        // Netty & Log4j2 zero-allocation fast paths
        setIfAbsent("io.netty.leakDetection.level", "DISABLED");
        setIfAbsent("io.netty.allocator.maxOrder", "9");
        setIfAbsent("log4j2.enable.threadlocals", "true");
        setIfAbsent("sodium.checks.issue2561", "false");
    }

    /**
     * Invoked via rewritten org.lwjgl.glfw.GLFW.nglfwCreateWindow(int, int, long, long, long).
     * Transparently requests hardware GL_KHR_no_error (WGL_ARB_create_context_no_error) inside the
     * GPU driver C++ binary, with 100% automatic fallback for legacy OpenGL 2.1 GPUs!
     */
    public static long hookGlfwCreateWindow(
            Class<?> glfwClass,
            int width,
            int height,
            long title,
            long monitor,
            long share
    ) throws Throwable {
        ClassLoader cl = glfwClass.getClassLoader();
        Class<?> fnCls = Class.forName("org.lwjgl.glfw.GLFW$Functions", true, cl);
        Class<?> jniCls = Class.forName("org.lwjgl.system.JNI", true, cl);

        long fnCreateWindow = fnCls.getField("CreateWindow").getLong(null);
        Method invokePPPP = jniCls.getMethod(
                "invokePPPP",
                int.class,
                int.class,
                long.class,
                long.class,
                long.class,
                long.class
        );

        // Try enabling hardware GL_KHR_no_error while preserving Mojang's raw GLFWErrorCallback pointer
        long prevErrCb = 0L;
        long fnSetErrorCb = 0L;
        Method invokePP = null;
        Method glfwWindowHint = null;
        boolean swappedCb = false;

        try {
            fnSetErrorCb = fnCls.getField("SetErrorCallback").getLong(null);
            invokePP = jniCls.getMethod("invokePP", long.class, long.class);
            glfwWindowHint = glfwClass.getMethod("glfwWindowHint", int.class, int.class);

            if (fnSetErrorCb != 0L) {
                prevErrCb = ((Long) invokePP.invoke(null, 0L, fnSetErrorCb)).longValue();
                swappedCb = true;
            }
            glfwWindowHint.invoke(null, GLFW_CONTEXT_NO_ERROR, 1);
        } catch (Throwable ignored) {
        }

        long win = ((Long) invokePPPP.invoke(
                null,
                width,
                height,
                title,
                monitor,
                share,
                fnCreateWindow
        )).longValue();

        if (win == 0L && glfwWindowHint != null) {
            // Legacy OpenGL 2.1 / older driver rejected no_error -> reset hint, restore callback, retry!
            try {
                glfwWindowHint.invoke(null, GLFW_CONTEXT_NO_ERROR, 0);
            } catch (Throwable ignored) {
            }
            if (swappedCb && invokePP != null) {
                try {
                    invokePP.invoke(null, prevErrCb, fnSetErrorCb);
                    swappedCb = false;
                } catch (Throwable ignored) {
                }
            }
            win = ((Long) invokePPPP.invoke(
                    null,
                    width,
                    height,
                    title,
                    monitor,
                    share,
                    fnCreateWindow
            )).longValue();
        }

        if (swappedCb && invokePP != null) {
            try {
                invokePP.invoke(null, prevErrCb, fnSetErrorCb);
            } catch (Throwable ignored) {
            }
        }

        if (win != 0L && nativeLoaded) {
            try {
                nativeOptimizeWindow();
            } catch (Throwable ignored) {
            }
        }
        return win;
    }

    /**
     * Invoked via rewritten org.lwjgl.glfw.GLFW.glfwMakeContextCurrent(long).
     * Binds the OpenGL context and enrolls Minecraft's Render Thread directly into Windows NT Kernel
     * MMCSS ("Games" Critical/High real-time multimedia scheduler) + DirectFlip HWND mode!
     */
    public static void hookGlfwMakeContextCurrent(Class<?> glfwClass, long window) throws Throwable {
        MethodHandle mh = cachedInvokePV;
        long fn = cachedFnMakeCurrent;
        if (mh == null || cachedGlfwClass != glfwClass) {
            ClassLoader cl = glfwClass.getClassLoader();
            Class<?> fnCls = Class.forName("org.lwjgl.glfw.GLFW$Functions", true, cl);
            Class<?> jniCls = Class.forName("org.lwjgl.system.JNI", true, cl);
            fn = fnCls.getField("MakeContextCurrent").getLong(null);
            mh = MethodHandles.publicLookup().findStatic(
                    jniCls,
                    "invokePV",
                    MethodType.methodType(void.class, long.class, long.class)
            );
            cachedFnMakeCurrent = fn;
            cachedInvokePV = mh;
            cachedGlfwClass = glfwClass;
        }

        mh.invokeExact(window, fn);

        if (window != 0L && THREAD_MMCSS_ENROLLED.get() == null) {
            THREAD_MMCSS_ENROLLED.set(Boolean.TRUE);
            try {
                Thread.currentThread().setPriority(Thread.MAX_PRIORITY);
            } catch (Throwable ignored) {
            }
            if (nativeLoaded) {
                try {
                    nativeBoostCurrentThread(perfMode, 0);
                    nativeOptimizeWindow();
                } catch (Throwable ignored) {
                }
            }
        }
    }

    private static void startThreadPriorityGovernor() {
        Thread gov = new Thread(new Runnable() {
            @Override
            public void run() {
                long started = System.currentTimeMillis();
                Thread[] scratch = new Thread[512];
                while (true) {
                    try {
                        governThreads(scratch);
                        long elapsed = System.currentTimeMillis() - started;
                        Thread.sleep(elapsed < 45_000L ? 2000L : 8000L);
                    } catch (InterruptedException e) {
                        return;
                    } catch (Throwable ignored) {
                    }
                }
            }
        }, "GoBoost-Governor");
        gov.setDaemon(true);
        gov.setPriority(Thread.MIN_PRIORITY + 1);
        gov.start();
    }

    private static void governThreads(Thread[] scratch) {
        ThreadGroup group = Thread.currentThread().getThreadGroup();
        if (group == null) return;
        while (group.getParent() != null) {
            group = group.getParent();
        }

        int count = group.enumerate(scratch, true);
        int bgPrio = perfMode ? Thread.MIN_PRIORITY : (Thread.NORM_PRIORITY - 2);

        for (int i = 0; i < count; i++) {
            Thread t = scratch[i];
            scratch[i] = null;
            if (t == null || !t.isAlive()) continue;

            String name = t.getName();
            if (name == null || name.isEmpty()) continue;

            if (name.equals("Render thread") || name.startsWith("Ixeris Event Polling")) {
                if (t.getPriority() != Thread.MAX_PRIORITY) {
                    t.setPriority(Thread.MAX_PRIORITY);
                }
            } else if (name.equals("Server thread") || name.startsWith("Sound engine")) {
                if (t.getPriority() != 8) {
                    t.setPriority(8);
                }
            } else if (isBackgroundWorkerThread(name)) {
                if (t.getPriority() > bgPrio) {
                    t.setPriority(bgPrio);
                }
            }
        }
    }

    private static boolean isBackgroundWorkerThread(String n) {
        return n.startsWith("Worker-Main")
                || n.startsWith("Worker-Bootstrap")
                || n.startsWith("ForkJoinPool")
                || n.startsWith("DH-")
                || n.startsWith("DistantHorizons")
                || n.startsWith("c2me")
                || n.startsWith("C2ME")
                || n.startsWith("JM-")
                || n.startsWith("journeymap")
                || n.startsWith("Essential")
                || n.startsWith("CraftPresence")
                || n.startsWith("IO-Worker")
                || n.startsWith("Download-")
                || n.startsWith("Telemetry")
                || n.startsWith("Yggdrasil")
                || n.startsWith("HttpClient-")
                || n.startsWith("Narrator");
    }

    private static final int PATCH_NONE = 0;
    private static final int PATCH_RETURN_VOID = 1;
    private static final int PATCH_RETURN_ZERO_INT = 2;
    private static final int PATCH_RETURN_ARG0_LONG = 3;
    private static final int PATCH_GLFW_CREATE_WINDOW = 4;
    private static final int PATCH_GLFW_MAKE_CURRENT = 5;

    public static final class HyperBytecodeTransformer implements ClassFileTransformer {
        @Override
        public byte[] transform(
                ClassLoader loader,
                String className,
                Class<?> classBeingRedefined,
                ProtectionDomain protectionDomain,
                byte[] classfileBuffer
        ) {
            if (className == null || classfileBuffer == null) return null;
            if (!isTargetClass(className)) {
                return null;
            }
            try {
                return transformTargetClass(className, classfileBuffer);
            } catch (Throwable ignored) {
                return null;
            }
        }
    }

    static boolean isTargetClass(String c) {
        return c.equals("org/lwjgl/opengl/GL11C")
                || c.equals("org/lwjgl/opengl/GL11")
                || c.equals("org/lwjgl/openal/AL10")
                || c.equals("org/lwjgl/openal/ALC10")
                || c.equals("org/lwjgl/opengl/GL43C")
                || c.equals("org/lwjgl/opengl/GL43")
                || c.equals("org/lwjgl/opengl/KHRDebug")
                || c.equals("org/lwjgl/opengl/EXTDebugLabel")
                || c.equals("org/lwjgl/opengl/EXTDebugMarker")
                || c.equals("org/lwjgl/system/Checks")
                || c.equals("org/lwjgl/glfw/GLFW")
                || c.equals("com/mojang/blaze3d/opengl/GlCommandEncoder")
                || c.equals("com/mojang/blaze3d/opengl/GlBuffer")
                || c.equals("com/mojang/blaze3d/audio/OpenAlUtil");
    }

    private static int decideMethodPatch(String className, int access, String mName, String mDesc) {
        if (mName == null || mDesc == null) return PATCH_NONE;
        // Never touch abstract or interface methods
        if ((access & 0x0400) != 0) return PATCH_NONE;

        if (className.equals("org/lwjgl/opengl/GL11C") || className.equals("org/lwjgl/opengl/GL11")) {
            if (mName.equals("glGetError") && mDesc.equals("()I")) {
                return PATCH_RETURN_ZERO_INT;
            }
            return PATCH_NONE;
        }

        if (className.equals("org/lwjgl/openal/AL10")) {
            if (mName.equals("alGetError") && mDesc.equals("()I")) {
                return PATCH_RETURN_ZERO_INT;
            }
            return PATCH_NONE;
        }

        if (className.equals("org/lwjgl/openal/ALC10")) {
            if (mName.equals("alcGetError") && mDesc.equals("(J)I")) {
                return PATCH_RETURN_ZERO_INT;
            }
            return PATCH_NONE;
        }

        if (className.equals("org/lwjgl/opengl/GL43C")
                || className.equals("org/lwjgl/opengl/GL43")
                || className.equals("org/lwjgl/opengl/KHRDebug")
                || className.equals("org/lwjgl/opengl/EXTDebugLabel")
                || className.equals("org/lwjgl/opengl/EXTDebugMarker")) {
            if (mDesc.endsWith(")V") && isGlDebugLabelMethod(mName)) {
                return PATCH_RETURN_VOID;
            }
            return PATCH_NONE;
        }

        if (className.equals("org/lwjgl/system/Checks")) {
            if ((access & 0x0008) != 0) { // static
                if (mName.equals("check") && mDesc.equals("(J)J")) {
                    return PATCH_RETURN_ARG0_LONG;
                }
                if (mDesc.endsWith(")V")
                        && mName.startsWith("check")
                        && !mName.startsWith("checkFunctions")) {
                    return PATCH_RETURN_VOID;
                }
            }
            return PATCH_NONE;
        }

        if (className.equals("org/lwjgl/glfw/GLFW")) {
            if ((access & 0x0008) != 0) {
                if (mName.equals("nglfwCreateWindow") && mDesc.equals("(IIJJJ)J")) {
                    return PATCH_GLFW_CREATE_WINDOW;
                }
                if (mName.equals("glfwMakeContextCurrent") && mDesc.equals("(J)V")) {
                    return PATCH_GLFW_MAKE_CURRENT;
                }
            }
            return PATCH_NONE;
        }

        if (className.equals("com/mojang/blaze3d/opengl/GlCommandEncoder")) {
            if (mName.equals("validateDraw") && mDesc.endsWith(")V")) {
                return PATCH_RETURN_VOID;
            }
            return PATCH_NONE;
        }

        if (className.equals("com/mojang/blaze3d/opengl/GlBuffer")) {
            if (mName.equals("checkCanBeUsed") && mDesc.equals("()V")) {
                return PATCH_RETURN_VOID;
            }
            return PATCH_NONE;
        }

        if (className.equals("com/mojang/blaze3d/audio/OpenAlUtil")) {
            if ((mName.equals("checkALError") || mName.equals("checkALCError")) && mDesc.endsWith(")Z")) {
                return PATCH_RETURN_ZERO_INT;
            }
            return PATCH_NONE;
        }

        return PATCH_NONE;
    }

    private static boolean isGlDebugLabelMethod(String m) {
        return m.equals("nglObjectLabel")
                || m.equals("glObjectLabel")
                || m.equals("nglObjectPtrLabel")
                || m.equals("glObjectPtrLabel")
                || m.equals("nglPushDebugGroup")
                || m.equals("glPushDebugGroup")
                || m.equals("glPopDebugGroup")
                || m.equals("nglDebugMessageInsert")
                || m.equals("glDebugMessageInsert")
                || m.equals("nglLabelObjectEXT")
                || m.equals("glLabelObjectEXT")
                || m.equals("nglInsertEventMarkerEXT")
                || m.equals("glInsertEventMarkerEXT")
                || m.equals("nglPushGroupMarkerEXT")
                || m.equals("glPushGroupMarkerEXT")
                || m.equals("glPopGroupMarkerEXT");
    }

    private static int countArgumentSlots(String desc, boolean isStatic) {
        int slots = isStatic ? 0 : 1;
        int len = desc.length();
        int i = 1; // skip '('
        while (i < len) {
            char c = desc.charAt(i);
            if (c == ')') break;
            if (c == 'J' || c == 'D') {
                slots += 2;
                i++;
            } else if (c == 'L') {
                slots += 1;
                int semi = desc.indexOf(';', i);
                if (semi < 0) break;
                i = semi + 1;
            } else if (c == '[') {
                while (i < len && desc.charAt(i) == '[') {
                    i++;
                }
                if (i < len && desc.charAt(i) == 'L') {
                    int semi = desc.indexOf(';', i);
                    if (semi < 0) break;
                    i = semi + 1;
                } else {
                    i++;
                }
                slots += 1;
            } else {
                slots += 1;
                i++;
            }
        }
        return slots;
    }

    static byte[] transformTargetClass(String className, byte[] src) throws Exception {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(src));
        int magic = in.readInt();
        if (magic != 0xCAFEBABE) return null;
        int minor = in.readUnsignedShort();
        int major = in.readUnsignedShort();

        int cpCount = in.readUnsignedShort();
        String[] utf8Values = new String[cpCount + 1];
        byte[][] cpRawEntries = new byte[cpCount + 1][];
        int codeAttrNameIdx = -1;

        for (int i = 1; i < cpCount; i++) {
            int tag = in.readUnsignedByte();
            ByteArrayOutputStream entryOut = new ByteArrayOutputStream(32);
            DataOutputStream e = new DataOutputStream(entryOut);
            e.writeByte(tag);

            switch (tag) {
                case 1: { // CONSTANT_Utf8
                    int len = in.readUnsignedShort();
                    byte[] bytes = new byte[len];
                    in.readFully(bytes);
                    e.writeShort(len);
                    e.write(bytes);
                    String str = new String(bytes, "UTF-8");
                    utf8Values[i] = str;
                    if ("Code".equals(str)) {
                        codeAttrNameIdx = i;
                    }
                    break;
                }
                case 3:
                case 4:
                case 9:
                case 10:
                case 11:
                case 12:
                case 17:
                case 18: {
                    byte[] b = new byte[4];
                    in.readFully(b);
                    e.write(b);
                    break;
                }
                case 5:
                case 6: {
                    byte[] b = new byte[8];
                    in.readFully(b);
                    e.write(b);
                    cpRawEntries[i] = entryOut.toByteArray();
                    i++;
                    continue;
                }
                case 7:
                case 8:
                case 16:
                case 19:
                case 20: {
                    byte[] b = new byte[2];
                    in.readFully(b);
                    e.write(b);
                    break;
                }
                case 15: {
                    byte[] b = new byte[3];
                    in.readFully(b);
                    e.write(b);
                    break;
                }
                default:
                    return null;
            }
            cpRawEntries[i] = entryOut.toByteArray();
        }

        ByteArrayOutputStream extraCpBuf = new ByteArrayOutputStream();
        DataOutputStream extraCpOut = new DataOutputStream(extraCpBuf);
        int nextCpIdx = cpCount;

        if (codeAttrNameIdx == -1) {
            codeAttrNameIdx = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "Code");
        }

        int glfwHookCreateMethodRefIdx = -1;
        int glfwHookMakeCurrentMethodRefIdx = -1;
        if (className.equals("org/lwjgl/glfw/GLFW")) {
            int agentNameUtf8 = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "com/tonnamstudio/goboost/GoBoostAgent");
            int agentClassIdx = nextCpIdx++;
            extraCpOut.writeByte(7); // CONSTANT_Class
            extraCpOut.writeShort(agentNameUtf8);

            int createNameUtf8 = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "hookGlfwCreateWindow");
            int createDescUtf8 = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "(Ljava/lang/Class;IIJJJ)J");
            int createNatIdx = nextCpIdx++;
            extraCpOut.writeByte(12); // CONSTANT_NameAndType
            extraCpOut.writeShort(createNameUtf8);
            extraCpOut.writeShort(createDescUtf8);
            glfwHookCreateMethodRefIdx = nextCpIdx++;
            extraCpOut.writeByte(10); // CONSTANT_Methodref
            extraCpOut.writeShort(agentClassIdx);
            extraCpOut.writeShort(createNatIdx);

            int mcNameUtf8 = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "hookGlfwMakeContextCurrent");
            int mcDescUtf8 = nextCpIdx++;
            writeUtf8CpEntry(extraCpOut, "(Ljava/lang/Class;J)V");
            int mcNatIdx = nextCpIdx++;
            extraCpOut.writeByte(12); // CONSTANT_NameAndType
            extraCpOut.writeShort(mcNameUtf8);
            extraCpOut.writeShort(mcDescUtf8);
            glfwHookMakeCurrentMethodRefIdx = nextCpIdx++;
            extraCpOut.writeByte(10); // CONSTANT_Methodref
            extraCpOut.writeShort(agentClassIdx);
            extraCpOut.writeShort(mcNatIdx);
        }

        int accessFlags = in.readUnsignedShort();
        int thisClass = in.readUnsignedShort();
        int superClass = in.readUnsignedShort();

        int interfacesCount = in.readUnsignedShort();
        byte[] interfacesBytes = new byte[interfacesCount * 2];
        in.readFully(interfacesBytes);

        // Read fields verbatim
        int fieldsCount = in.readUnsignedShort();
        ByteArrayOutputStream fieldsBuf = new ByteArrayOutputStream();
        DataOutputStream fieldsOut = new DataOutputStream(fieldsBuf);
        fieldsOut.writeShort(fieldsCount);
        for (int f = 0; f < fieldsCount; f++) {
            fieldsOut.writeShort(in.readUnsignedShort());
            fieldsOut.writeShort(in.readUnsignedShort());
            fieldsOut.writeShort(in.readUnsignedShort());
            int ac = in.readUnsignedShort();
            fieldsOut.writeShort(ac);
            for (int a = 0; a < ac; a++) {
                fieldsOut.writeShort(in.readUnsignedShort());
                int alen = in.readInt();
                fieldsOut.writeInt(alen);
                byte[] ab = new byte[alen];
                in.readFully(ab);
                fieldsOut.write(ab);
            }
        }

        // Read & patch methods
        int methodsCount = in.readUnsignedShort();
        ByteArrayOutputStream methodsBuf = new ByteArrayOutputStream();
        DataOutputStream methodsOut = new DataOutputStream(methodsBuf);
        methodsOut.writeShort(methodsCount);
        boolean patched = false;

        for (int m = 0; m < methodsCount; m++) {
            int mAccess = in.readUnsignedShort();
            int mNameIdx = in.readUnsignedShort();
            int mDescIdx = in.readUnsignedShort();
            int mAttrCount = in.readUnsignedShort();

            String mName = mNameIdx < utf8Values.length ? utf8Values[mNameIdx] : null;
            String mDesc = mDescIdx < utf8Values.length ? utf8Values[mDescIdx] : null;
            int patchKind = decideMethodPatch(className, mAccess, mName, mDesc);

            if (patchKind != PATCH_NONE) {
                for (int a = 0; a < mAttrCount; a++) {
                    in.readUnsignedShort();
                    int alen = in.readInt();
                    byte[] skip = new byte[alen];
                    in.readFully(skip);
                }

                // Clear ACC_NATIVE (0x0100) and ACC_ABSTRACT (0x0400)
                int cleanAccess = mAccess & ~(0x0100 | 0x0400);
                boolean isStatic = (cleanAccess & 0x0008) != 0;
                int maxLocals = countArgumentSlots(mDesc, isStatic);

                methodsOut.writeShort(cleanAccess);
                methodsOut.writeShort(mNameIdx);
                methodsOut.writeShort(mDescIdx);
                methodsOut.writeShort(1); // 1 attribute: Code
                methodsOut.writeShort(codeAttrNameIdx);

                if (patchKind == PATCH_RETURN_VOID) {
                    methodsOut.writeInt(13); // 2 + 2 + 4 + 1 + 2 + 2
                    methodsOut.writeShort(0); // max_stack = 0
                    methodsOut.writeShort(maxLocals);
                    methodsOut.writeInt(1); // code_length = 1
                    methodsOut.writeByte(0xB1); // return
                    methodsOut.writeShort(0);
                    methodsOut.writeShort(0);
                } else if (patchKind == PATCH_RETURN_ZERO_INT) {
                    methodsOut.writeInt(14); // 2 + 2 + 4 + 2 + 2 + 2
                    methodsOut.writeShort(1); // max_stack = 1
                    methodsOut.writeShort(maxLocals);
                    methodsOut.writeInt(2); // code_length = 2
                    methodsOut.writeByte(0x03); // iconst_0
                    methodsOut.writeByte(0xAC); // ireturn
                    methodsOut.writeShort(0);
                    methodsOut.writeShort(0);
                } else if (patchKind == PATCH_RETURN_ARG0_LONG) {
                    methodsOut.writeInt(14); // 2 + 2 + 4 + 2 + 2 + 2
                    methodsOut.writeShort(2); // max_stack = 2 (long)
                    methodsOut.writeShort(maxLocals);
                    methodsOut.writeInt(2); // code_length = 2
                    methodsOut.writeByte(0x1E); // lload_0
                    methodsOut.writeByte(0xAD); // lreturn
                    methodsOut.writeShort(0);
                    methodsOut.writeShort(0);
                } else if (patchKind == PATCH_GLFW_CREATE_WINDOW) {
                    // ldc_w <thisClass>; iload_0; iload_1; lload_2; lload 4; lload 6; invokestatic hook; lreturn
                    methodsOut.writeInt(26); // 2 + 2 + 4 + 14 + 2 + 2
                    methodsOut.writeShort(9); // max_stack = 1 + 1 + 1 + 2 + 2 + 2 = 9
                    methodsOut.writeShort(8); // max_locals = 8
                    methodsOut.writeInt(14); // code_length = 14
                    methodsOut.writeByte(0x13); // ldc_w
                    methodsOut.writeShort(thisClass);
                    methodsOut.writeByte(0x1A); // iload_0
                    methodsOut.writeByte(0x1B); // iload_1
                    methodsOut.writeByte(0x20); // lload_2
                    methodsOut.writeByte(0x16); // lload
                    methodsOut.writeByte(4);
                    methodsOut.writeByte(0x16); // lload
                    methodsOut.writeByte(6);
                    methodsOut.writeByte(0xB8); // invokestatic
                    methodsOut.writeShort(glfwHookCreateMethodRefIdx);
                    methodsOut.writeByte(0xAD); // lreturn
                    methodsOut.writeShort(0);
                    methodsOut.writeShort(0);
                } else if (patchKind == PATCH_GLFW_MAKE_CURRENT) {
                    // ldc_w <thisClass>; lload_0; invokestatic hook; return
                    methodsOut.writeInt(20); // 2 + 2 + 4 + 8 + 2 + 2
                    methodsOut.writeShort(3); // max_stack = 1 + 2 = 3
                    methodsOut.writeShort(2); // max_locals = 2
                    methodsOut.writeInt(8); // code_length = 8
                    methodsOut.writeByte(0x13); // ldc_w
                    methodsOut.writeShort(thisClass);
                    methodsOut.writeByte(0x1E); // lload_0
                    methodsOut.writeByte(0xB8); // invokestatic
                    methodsOut.writeShort(glfwHookMakeCurrentMethodRefIdx);
                    methodsOut.writeByte(0xB1); // return
                    methodsOut.writeShort(0);
                    methodsOut.writeShort(0);
                }
                patched = true;
            } else {
                methodsOut.writeShort(mAccess);
                methodsOut.writeShort(mNameIdx);
                methodsOut.writeShort(mDescIdx);
                methodsOut.writeShort(mAttrCount);
                for (int a = 0; a < mAttrCount; a++) {
                    methodsOut.writeShort(in.readUnsignedShort());
                    int alen = in.readInt();
                    methodsOut.writeInt(alen);
                    byte[] ab = new byte[alen];
                    in.readFully(ab);
                    methodsOut.write(ab);
                }
            }
        }

        if (!patched) return null;

        ByteArrayOutputStream restBuf = new ByteArrayOutputStream();
        byte[] tmp = new byte[4096];
        int r;
        while ((r = in.read(tmp)) != -1) {
            restBuf.write(tmp, 0, r);
        }

        ByteArrayOutputStream outBytes = new ByteArrayOutputStream(src.length + 128);
        DataOutputStream out = new DataOutputStream(outBytes);
        out.writeInt(0xCAFEBABE);
        out.writeShort(minor);
        out.writeShort(major);
        out.writeShort(nextCpIdx);
        for (int i = 1; i < cpCount; i++) {
            if (cpRawEntries[i] != null) {
                out.write(cpRawEntries[i]);
            }
        }
        extraCpOut.flush();
        out.write(extraCpBuf.toByteArray());
        out.writeShort(accessFlags);
        out.writeShort(thisClass);
        out.writeShort(superClass);
        out.writeShort(interfacesCount);
        out.write(interfacesBytes);
        out.write(fieldsBuf.toByteArray());
        out.write(methodsBuf.toByteArray());
        out.write(restBuf.toByteArray());
        out.flush();
        return outBytes.toByteArray();
    }

    private static void writeUtf8CpEntry(DataOutputStream out, String s) throws Exception {
        out.writeByte(1);
        byte[] bytes = s.getBytes("UTF-8");
        out.writeShort(bytes.length);
        out.write(bytes);
    }
}

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <jni.h>

/* Force legacy & modern NVIDIA Optimus and AMD Enduro/PowerXpress laptop drivers
   onto the dedicated High-Performance GPU even on WDDM 1.1-2.3 Windows systems. */
__declspec(dllexport) DWORD NvOptimusEnablement = 0x00000001;
__declspec(dllexport) int AmdPowerXpressRequestHighPerformance = 1;

typedef struct _GB_POWER_THROTTLING_STATE {
    ULONG Version;
    ULONG ControlMask;
    ULONG StateMask;
} GB_POWER_THROTTLING_STATE;

typedef struct _GB_MEMORY_PRIORITY_INFO {
    ULONG MemoryPriority;
} GB_MEMORY_PRIORITY_INFO;

typedef LONG (NTAPI *PFN_NtSetTimerResolution)(ULONG DesiredResolution, BOOLEAN SetResolution, PULONG CurrentResolution);
typedef UINT (WINAPI *PFN_timeBeginPeriod)(UINT uPeriod);
typedef BOOL (WINAPI *PFN_SetProcessInformation)(HANDLE hProcess, DWORD ProcessInformationClass, LPVOID ProcessInformation, DWORD ProcessInformationSize);
typedef BOOL (WINAPI *PFN_SetThreadInformation)(HANDLE hThread, DWORD ThreadInformationClass, LPVOID ThreadInformation, DWORD ThreadInformationSize);
typedef HANDLE (WINAPI *PFN_AvSetMmThreadCharacteristicsW)(LPCWSTR TaskName, LPDWORD TaskIndex);
typedef BOOL (WINAPI *PFN_AvSetMmThreadPriority)(HANDLE AvrtHandle, int Priority);
typedef HRESULT (WINAPI *PFN_DwmEnableMMCSS)(BOOL fEnableMMCSS);
typedef HRESULT (WINAPI *PFN_DwmSetWindowAttribute)(HWND hwnd, DWORD dwAttribute, LPCVOID pvAttribute, DWORD cbAttribute);

BOOL WINAPI DllMain(HINSTANCE hinstDLL, DWORD fdwReason, LPVOID lpvReserved) {
    (void)lpvReserved;
    if (fdwReason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hinstDLL);
        /* Trigger NVIDIA Optimus shim initialization on legacy dual-GPU laptops */
        LoadLibraryA("nvinitx.dll");
    }
    return TRUE;
}

static PFN_SetThreadInformation resolve_set_thread_info(void) {
    HMODULE hKBase = GetModuleHandleA("kernelbase.dll");
    if (hKBase) {
        PFN_SetThreadInformation fn = (PFN_SetThreadInformation)(void*)GetProcAddress(hKBase, "SetThreadInformation");
        if (fn) return fn;
    }
    HMODULE hK32 = GetModuleHandleA("kernel32.dll");
    if (hK32) {
        return (PFN_SetThreadInformation)(void*)GetProcAddress(hK32, "SetThreadInformation");
    }
    return NULL;
}

static PFN_SetProcessInformation resolve_set_process_info(void) {
    HMODULE hKBase = GetModuleHandleA("kernelbase.dll");
    if (hKBase) {
        PFN_SetProcessInformation fn = (PFN_SetProcessInformation)(void*)GetProcAddress(hKBase, "SetProcessInformation");
        if (fn) return fn;
    }
    HMODULE hK32 = GetModuleHandleA("kernel32.dll");
    if (hK32) {
        return (PFN_SetProcessInformation)(void*)GetProcAddress(hK32, "SetProcessInformation");
    }
    return NULL;
}

JNIEXPORT void JNICALL Java_com_tonnamstudio_goboost_GoBoostAgent_nativeInitProcess(
    JNIEnv *env,
    jclass cls,
    jboolean perfMode,
    jboolean lowCore
) {
    (void)env;
    (void)cls;

    HANDLE hProc = GetCurrentProcess();
    SetProcessPriorityBoost(hProc, FALSE);

    PFN_SetProcessInformation fnSetProcInfo = resolve_set_process_info();
    if (fnSetProcInfo) {
        /* Disable BOTH Windows EcoQoS Execution-Speed Throttling (0x1) AND
           Windows 11 Per-Process Ignore-Timer-Resolution Throttling (0x4)! */
        GB_POWER_THROTTLING_STATE pts;
        pts.Version = 1;
        pts.ControlMask = 0x1 | 0x4;
        pts.StateMask = 0;
        if (!fnSetProcInfo(hProc, 4 /* ProcessPowerThrottling */, &pts, sizeof(pts))) {
            pts.ControlMask = 0x1;
            fnSetProcInfo(hProc, 4, &pts, sizeof(pts));
        }

        /* Lock normal high-retention memory priority (5) so Windows Standby/Compression
           never pages out Minecraft's heap or OpenGL driver textures. */
        GB_MEMORY_PRIORITY_INFO mpi;
        mpi.MemoryPriority = 5;
        fnSetProcInfo(hProc, 0 /* ProcessMemoryPriority */, &mpi, sizeof(mpi));
    }

    /* Windows 11 22H2+ isolates timer resolution PER-PROCESS!
       Setting 0.5ms (desktop) / 1.0ms (Turbo-safe 2C/4T laptop) INSIDE javaw.exe
       eliminates 15.6ms LockSupport.parkNanos & GLFW frame-pacing jitter. */
    HMODULE hNtdll = GetModuleHandleA("ntdll.dll");
    if (hNtdll && (perfMode || !lowCore)) {
        PFN_NtSetTimerResolution fnNtTimer =
            (PFN_NtSetTimerResolution)(void*)GetProcAddress(hNtdll, "NtSetTimerResolution");
        if (fnNtTimer) {
            ULONG cur = 0;
            ULONG target = lowCore ? 10000UL : 5000UL;
            fnNtTimer(target, TRUE, &cur);
        }
    }

    HMODULE hWinmm = LoadLibraryA("winmm.dll");
    if (hWinmm) {
        PFN_timeBeginPeriod fnTimeBegin =
            (PFN_timeBeginPeriod)(void*)GetProcAddress(hWinmm, "timeBeginPeriod");
        if (fnTimeBegin) {
            fnTimeBegin(1);
        }
    }

    if (perfMode) {
        HMODULE hDwm = LoadLibraryA("dwmapi.dll");
        if (hDwm) {
            PFN_DwmEnableMMCSS fnDwmMmcss =
                (PFN_DwmEnableMMCSS)(void*)GetProcAddress(hDwm, "DwmEnableMMCSS");
            if (fnDwmMmcss) {
                fnDwmMmcss(TRUE);
            }
        }
    }
}

JNIEXPORT jint JNICALL Java_com_tonnamstudio_goboost_GoBoostAgent_nativeBoostCurrentThread(
    JNIEnv *env,
    jclass cls,
    jboolean perfMode,
    jint role
) {
    (void)env;
    (void)cls;

    HANDLE hThread = GetCurrentThread();
    jint resultMask = 0;

    SetThreadPriorityBoost(hThread, FALSE);
    if (SetThreadPriority(hThread, THREAD_PRIORITY_HIGHEST)) {
        resultMask |= 1;
    }

    PFN_SetThreadInformation fnSetThreadInfo = resolve_set_thread_info();
    if (fnSetThreadInfo) {
        GB_POWER_THROTTLING_STATE pts;
        pts.Version = 1;
        pts.ControlMask = 1;
        pts.StateMask = 0;
        if (fnSetThreadInfo(hThread, 3 /* ThreadPowerThrottling */, &pts, sizeof(pts))) {
            resultMask |= 2;
        }

        GB_MEMORY_PRIORITY_INFO mpi;
        mpi.MemoryPriority = 5;
        fnSetThreadInfo(hThread, 0 /* ThreadMemoryPriority */, &mpi, sizeof(mpi));
    }

    /* Enroll Render Thread directly into Windows NT Kernel Multimedia Class Scheduler (MMCSS "Games")
       - Kernel real-time multimedia priority band (21-25), identical to Unreal Engine 5 / Valorant / CS2! */
    HMODULE hAvrt = LoadLibraryA("avrt.dll");
    if (hAvrt) {
        PFN_AvSetMmThreadCharacteristicsW fnAvSet =
            (PFN_AvSetMmThreadCharacteristicsW)(void*)GetProcAddress(hAvrt, "AvSetMmThreadCharacteristicsW");
        PFN_AvSetMmThreadPriority fnAvPrio =
            (PFN_AvSetMmThreadPriority)(void*)GetProcAddress(hAvrt, "AvSetMmThreadPriority");
        if (fnAvSet) {
            DWORD taskIdx = 0;
            HANDLE hMmcss = fnAvSet(L"Games", &taskIdx);
            if (hMmcss) {
                resultMask |= 4;
                if (fnAvPrio) {
                    /* AVRT_PRIORITY_CRITICAL = 2, AVRT_PRIORITY_HIGH = 1, AVRT_PRIORITY_NORMAL = 0 */
                    int avPrio = (role == 0) ? (perfMode ? 2 : 1) : 0;
                    fnAvPrio(hMmcss, avPrio);
                }
            }
        }
    }

    return resultMask;
}

typedef struct _GB_ENUM_CTX {
    DWORD pid;
    PFN_DwmSetWindowAttribute fnDwmAttr;
} GB_ENUM_CTX;

static BOOL CALLBACK enum_window_cb(HWND hwnd, LPARAM lParam) {
    GB_ENUM_CTX *ctx = (GB_ENUM_CTX*)lParam;
    DWORD winPid = 0;
    GetWindowThreadProcessId(hwnd, &winPid);
    if (winPid != ctx->pid || !IsWindowVisible(hwnd)) {
        return TRUE;
    }

    if (ctx->fnDwmAttr) {
        BOOL disableTransitions = TRUE;
        ctx->fnDwmAttr(hwnd, 3 /* DWMWA_TRANSITIONS_FORCEDISABLED */, &disableTransitions, sizeof(disableTransitions));

        /* Check if borderless / fullscreen (WS_POPUP or no caption): disable DWM rounded corner shader
           pass so Windows 11 engages zero-copy Independent Flip / DirectFlip hardware scanout! */
        LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        if ((style & WS_POPUP) != 0 || (style & WS_CAPTION) == 0) {
            DWORD doNotRound = 1; /* DWMWCP_DONOTROUND */
            ctx->fnDwmAttr(hwnd, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &doNotRound, sizeof(doNotRound));
        }
    }
    return TRUE;
}

JNIEXPORT void JNICALL Java_com_tonnamstudio_goboost_GoBoostAgent_nativeOptimizeWindow(
    JNIEnv *env,
    jclass cls
) {
    (void)env;
    (void)cls;

    HMODULE hDwm = LoadLibraryA("dwmapi.dll");
    PFN_DwmSetWindowAttribute fnDwmAttr = NULL;
    if (hDwm) {
        fnDwmAttr = (PFN_DwmSetWindowAttribute)(void*)GetProcAddress(hDwm, "DwmSetWindowAttribute");
    }

    GB_ENUM_CTX ctx;
    ctx.pid = GetCurrentProcessId();
    ctx.fnDwmAttr = fnDwmAttr;
    EnumWindows(enum_window_cb, (LPARAM)&ctx);
}

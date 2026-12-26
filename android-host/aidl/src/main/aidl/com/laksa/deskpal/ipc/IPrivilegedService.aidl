package com.laksa.deskpal.ipc;

import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.os.ParcelFileDescriptor;
import com.laksa.deskpal.ipc.CapabilityReport;
import com.laksa.deskpal.ipc.CreatedDisplay;
import com.laksa.deskpal.ipc.TaskInfoData;

/**
 * Binder interface between the app process and the privileged process
 * (started by Deskpal Starter, shell uid). See PLAN.md section 5.2.
 *
 * Transaction codes are fixed explicitly so that an app update talking to an
 * older still-running daemon fails loudly instead of calling the wrong method.
 * New methods get new codes; never reuse a code.
 *
 * Errors are reported by throwing IllegalStateException / IllegalArgumentException /
 * SecurityException, which Binder carries back to the caller with their message.
 */
interface IPrivilegedService {
    /** Called when the service should stop (kept at the transaction id used since the Shizuku era). */
    void destroy() = 16777114;

    /** Stop the privileged daemon process. */
    void exit() = 1;

    /** Returns the privileged process' SystemClock.elapsedRealtimeNanos(), for RTT and liveness checks. */
    long ping() = 2;

    /** Android version, device, shell permissions and virtual-display related capabilities. */
    CapabilityReport probeCapabilities() = 3;

    /**
     * Creates a virtual display that renders into [surface] (owned by the app process,
     * normally a MediaCodec input surface). [options] is a bitmask of DisplayOptions.*;
     * the privileged side maps it to the Android flags this version supports.
     * [clientToken] is any binder owned by the caller: when the caller process dies,
     * its displays are released.
     */
    CreatedDisplay createDisplay(in Surface surface, int width, int height, int dpi, int options, IBinder clientToken) = 4;

    /** Releases a display created by createDisplay(). Unknown ids are ignored. */
    void destroyDisplay(int displayId) = 5;

    /**
     * Starts [component] ("package/.Activity" or "package/full.ClassName") on [displayId].
     * [freeform] asks for a freeform window when the device supports it.
     * Returns the command output (for logging); throws on failure.
     */
    String launchApp(String component, int displayId, boolean freeform) = 6;

    /** versionCode of the app build this daemon was started from; the app replaces a mismatching daemon. */
    int getVersion() = 7;

    /**
     * Injects a mouse event into [displayId] (M4). The privileged side sets the display id and,
     * for ACTION_BUTTON_PRESS/RELEASE, the hidden action button. Oneway: calls from one proxy
     * arrive in order, and mouse moves must not wait for a reply.
     */
    oneway void injectMotion(in MotionEvent event, int displayId, int actionButton) = 8;

    /** Injects a key event into [displayId] (M4, ADR-007). */
    oneway void injectKey(in KeyEvent event, int displayId) = 9;

    /** Tasks (app windows) on [displayId], front to back (M5). */
    List<TaskInfoData> listTasks(int displayId) = 10;

    /** Brings a task to the front with input focus; un-minimizes it first if needed. */
    void focusTask(int displayId, int taskId) = 11;

    /** Hides a task (taskbar minimize). focusTask() shows it again. */
    void minimizeTask(int displayId, int taskId) = 12;

    /** Closes a task. */
    boolean closeTask(int taskId) = 13;

    /** Moves/resizes a freeform task, in display pixels. */
    boolean resizeTask(int taskId, int left, int top, int right, int bottom) = 14;

    /** Lets the calling app draw overlay windows (the desktop taskbar and Start menu, M5). */
    void allowOverlay() = 15;

    /** Turns a task on [displayId] into a freeform window with the given bounds (keeps the taskbar visible). */
    void makeFreeform(int displayId, int taskId, int left, int top, int right, int bottom) = 16;

    /** Tasks on [displayId] whose windows hide other apps' overlays (Settings, banking apps). */
    int[] overlayBlockers(int displayId) = 17;

    /** Sets a task's windowing mode (1 fullscreen, 5 freeform) and bounds. */
    void setTaskWindowing(int displayId, int taskId, int mode, int left, int top, int right, int bottom) = 18;

    @nullable String getClipboardText() = 19;
    void setClipboardText(String text) = 20;
    /** PCM16 stereo 48 kHz pipe; each frame is u64 pts_us, u32 bytes, PCM. */
    ParcelFileDescriptor startAudioCapture(IBinder lifetimeToken) = 21;
    void stopAudioCapture(IBinder lifetimeToken) = 22;
    /** Changes the size of a display from createDisplay() and moves it to [surface]; its apps stay. */
    void resizeDisplay(int displayId, in Surface surface, int width, int height, int dpi) = 23;
    /** launchApp() as a freeform window that opens at these bounds from its first frame. */
    String launchAppAt(String component, int displayId, int left, int top, int right, int bottom) = 24;
}

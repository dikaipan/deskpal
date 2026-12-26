package com.laksa.tvprobe;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.hardware.display.DisplayManager;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.Display;
import android.view.InputEvent;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.LinearLayout;
import android.hardware.display.VirtualDisplay;
import android.view.View;
import android.view.WindowManager;

/**
 * T0 experiment (docs/TV-PLAN.md): draws a millisecond clock on the phone and on any
 * presentation display, and logs which display receives mouse and keyboard input.
 * Log tag: TvProbe. Not part of the product.
 */
public class ProbeActivity extends Activity implements DisplayManager.DisplayListener {
    private static final String TAG = "TvProbe";
    private final long start = SystemClock.uptimeMillis();
    private DisplayManager displays;
    private Presentation presentation;
    private PatternView phoneView;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        displays = getSystemService(DisplayManager.class);
        phoneView = new PatternView(this, "HP");
        if (getIntent().getBooleanExtra("simulate", false)) setContentView(simulatedTv());
        else setContentView(phoneView);
    }

    /** No TV at hand: a private presentation display whose picture is shown under the phone view. */
    private View simulatedTv() {
        SurfaceView screen = new SurfaceView(this);
        screen.getHolder().setFixedSize(1920, 1080);
        screen.getHolder().addCallback(new SurfaceHolder.Callback() {
            private VirtualDisplay tv;

            @Override public void surfaceCreated(SurfaceHolder holder) { }

            @Override public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
                if (tv == null && w == 1920 && h == 1080) {
                    tv = displays.createVirtualDisplay("tv-tiruan", w, h, 240, holder.getSurface(),
                            DisplayManager.VIRTUAL_DISPLAY_FLAG_PRESENTATION
                                    | DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY);
                }
            }

            @Override public void surfaceDestroyed(SurfaceHolder holder) {
                if (tv != null) tv.release();
                tv = null;
            }
        });
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.addView(phoneView, new LinearLayout.LayoutParams(-1, 0, 1));
        int width = getResources().getDisplayMetrics().widthPixels;
        layout.addView(screen, new LinearLayout.LayoutParams(width, width * 9 / 16));
        return layout;
    }

    @Override
    protected void onStart() {
        super.onStart();
        displays.registerDisplayListener(this, null);
        refresh();
    }

    @Override
    protected void onStop() {
        displays.unregisterDisplayListener(this);
        dismiss();
        super.onStop();
    }

    @Override public void onDisplayAdded(int id) { refresh(); }
    @Override public void onDisplayRemoved(int id) { refresh(); }
    @Override public void onDisplayChanged(int id) { }

    private void dismiss() {
        if (presentation != null) presentation.dismiss();
        presentation = null;
    }

    private void refresh() {
        for (Display d : displays.getDisplays()) {
            Log.i(TAG, "display " + d.getDisplayId() + " '" + d.getName() + "' flags=" + d.getFlags()
                    + " mode=" + d.getMode());
        }
        Display[] targets = displays.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        Display target = targets.length > 0 ? targets[0] : null;
        if (presentation != null && target != null
                && presentation.getDisplay().getDisplayId() == target.getDisplayId()) return;
        dismiss();
        phoneView.status = target == null ? "Belum ada layar tambahan" : "Layar tambahan: " + target.getName();
        Log.i(TAG, phoneView.status);
        if (target == null) return;
        presentation = new Presentation(this, target) {
            @Override
            protected void onCreate(Bundle state) {
                super.onCreate(state);
                setContentView(new PatternView(getContext(), "TV"));
            }

            @Override
            public boolean dispatchKeyEvent(KeyEvent e) {
                logInput("tv", e);
                return super.dispatchKeyEvent(e);
            }

            @Override
            public boolean dispatchGenericMotionEvent(MotionEvent e) {
                logInput("tv", e);
                return super.dispatchGenericMotionEvent(e);
            }

            @Override
            public boolean dispatchTouchEvent(MotionEvent e) {
                logInput("tv", e);
                return super.dispatchTouchEvent(e);
            }
        };
        presentation.show();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        logInput("phone", e);
        return super.dispatchKeyEvent(e);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent e) {
        logInput("phone", e);
        return super.dispatchGenericMotionEvent(e);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent e) {
        logInput("phone", e);
        return super.dispatchTouchEvent(e);
    }

    /** Logs the window and device only, never which key was pressed. */
    private static void logInput(String window, InputEvent e) {
        String kind = e instanceof KeyEvent ? "key" : "motion action=" + ((MotionEvent) e).getActionMasked();
        Log.i(TAG, "input window=" + window + " " + kind + " source=0x" + Integer.toHexString(e.getSource())
                + " device=" + (e.getDevice() == null ? "?" : e.getDevice().getName()));
    }

    private class PatternView extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final String label;
        String status = "";

        PatternView(Context context, String label) {
            super(context);
            this.label = label;
        }

        @Override
        protected void onDraw(Canvas canvas) {
            long ms = SystemClock.uptimeMillis() - start;
            int w = getWidth(), h = getHeight();
            canvas.drawColor(Color.BLACK);
            paint.setColor(Color.WHITE);
            paint.setTextSize(Math.min(w, h) / 8f);
            canvas.drawText(label + "  " + ms + " ms", w / 20f, h / 3f, paint);
            paint.setTextSize(Math.min(w, h) / 24f);
            canvas.drawText(status, w / 20f, h / 2f, paint);
            float x = (ms % 2000) / 2000f * w;
            canvas.drawRect(x, h * 0.7f, x + w / 20f, h * 0.8f, paint);
            postInvalidateOnAnimation();
        }
    }
}

package com.contoh.app;

import android.app.Activity;
import android.os.Bundle;

/** Mencatat urutan lifecycle; proses berhenti di {@code onResume}. */
public class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        System.out.println("onCreate " + getApplication().getClass().getName());
    }

    @Override
    protected void onStart() {
        super.onStart();
        System.out.println("onStart " + getComponentName().flattenToShortString());
    }

    @Override
    protected void onResume() {
        super.onResume();
        System.out.println("onResume");
        // shortcut: sebelum window ditambahkan, yang baru dikerjakan irisan 5.
        System.exit(0);
    }
}

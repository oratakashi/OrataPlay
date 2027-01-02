package com.contoh.app;

import android.app.Activity;
import android.os.Bundle;
import android.os.Handler;

/** Mencatat urutan lifecycle; proses berhenti sesudah resume. */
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
        // shortcut: window belum ada (P2-09), jadi activity selesai sebelum ditambahkan. Keluar
        // sesudah transaksinya tuntas, supaya "sudah resume" sempat dilaporkan.
        finish();
        new Handler().post(new Runnable() {
            @Override
            public void run() {
                System.exit(0);
            }
        });
    }
}

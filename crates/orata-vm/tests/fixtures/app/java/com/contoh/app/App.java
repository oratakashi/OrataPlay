package com.contoh.app;

import android.app.Application;

public class App extends Application {
    @Override
    public void onCreate() {
        super.onCreate();
        System.out.println("Application.onCreate " + getPackageName());
    }
}

package com.contoh.app;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.os.Bundle;
import android.os.Handler;
import android.util.TypedValue;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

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
        draw();
        drawText();
        drawButton();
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

    /** Hierarki {@code View} asli digambar ke bitmap, tanpa window (P2-08). */
    private void draw() {
        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setBackgroundColor(Color.WHITE);
        column.setPadding(5, 5, 5, 5);
        View top = new View(this);
        top.setBackgroundColor(Color.RED);
        column.addView(top, new LinearLayout.LayoutParams(20, 10));
        View bottom = new View(this);
        bottom.setBackgroundColor(Color.BLUE);
        column.addView(bottom, new LinearLayout.LayoutParams(30, 10));

        int exact = View.MeasureSpec.makeMeasureSpec(50, View.MeasureSpec.EXACTLY);
        column.measure(exact, exact);
        column.layout(0, 0, 50, 50);
        Bitmap bitmap = Bitmap.createBitmap(50, 50, Bitmap.Config.ARGB_8888);
        column.draw(new Canvas(bitmap));
        int[][] points = {{1, 1}, {10, 10}, {28, 10}, {28, 20}, {40, 40}};
        for (int[] point : points) {
            System.out.println(Integer.toHexString(bitmap.getPixel(point[0], point[1])));
        }
    }

    /** {@code TextView} satu baris: teks hitam di atas putih. */
    private void drawText() {
        TextView label = new TextView(this);
        label.setSingleLine(true);
        label.setText("Halo");
        label.setTextSize(TypedValue.COMPLEX_UNIT_PX, 20);
        label.setTextColor(Color.BLACK);
        label.setBackgroundColor(Color.WHITE);
        int any = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED);
        label.measure(any, any);
        label.layout(0, 0, label.getMeasuredWidth(), label.getMeasuredHeight());
        Bitmap bitmap = Bitmap.createBitmap(
                label.getWidth(), label.getHeight(), Bitmap.Config.ARGB_8888);
        label.draw(new Canvas(bitmap));
        int dark = 0;
        for (int x = 0; x < bitmap.getWidth(); x++) {
            for (int y = 0; y < bitmap.getHeight(); y++) {
                if (bitmap.getPixel(x, y) == Color.BLACK) {
                    dark++;
                }
            }
        }
        System.out.println(label.getText() + " " + (label.getWidth() > 30) + " " + (dark > 20));
    }

    /** {@code Button} bertema bawaan: klik mengubah teksnya, lalu digambar. */
    private void drawButton() {
        final Button button = new Button(this);
        button.setText("Tekan");
        button.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                button.setText("Ditekan");
            }
        });
        button.performClick();
        int any = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED);
        button.measure(any, any);
        button.layout(0, 0, button.getMeasuredWidth(), button.getMeasuredHeight());
        Bitmap bitmap = Bitmap.createBitmap(
                button.getWidth(), button.getHeight(), Bitmap.Config.ARGB_8888);
        button.draw(new Canvas(bitmap));
        int middle = bitmap.getPixel(bitmap.getWidth() / 2, 8);
        System.out.println(button.getText() + " " + button.getWidth() + "x" + button.getHeight()
                + " " + Integer.toHexString(middle));
    }
}

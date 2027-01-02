package com.contoh.app;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.os.Bundle;
import android.os.Handler;
import android.util.TypedValue;
import android.view.MotionEvent;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Mencatat urutan lifecycle; proses berhenti sesudah resume. */
public class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        System.out.println("onCreate " + getApplication().getClass().getName());
        restored = saved != null && saved.getInt("tanda") == 7;
        setContentView(getResources().getIdentifier("screen", "layout", getPackageName()));
    }

    /** Dibuat ulang sesudah ukuran window berubah, dengan state dari instance sebelumnya. */
    private boolean restored;

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putInt("tanda", 7);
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
        drawImage();
        drawResource();
        drawScreen();
        // Diisi dari window: ketikan ke kolom teks, dan roda mouse di mana saja.
        final EditText field = (EditText)
                findViewById(getResources().getIdentifier("field", "id", getPackageName()));
        field.requestFocus();
        final float[] scrolled = {0, 0};
        getWindow().getDecorView().setOnGenericMotionListener(new View.OnGenericMotionListener() {
            @Override
            public boolean onGenericMotion(View view, MotionEvent event) {
                // Hover juga lewat sini, dengan kedua sumbu nol.
                scrolled[0] += event.getAxisValue(MotionEvent.AXIS_VSCROLL);
                scrolled[1] += event.getAxisValue(MotionEvent.AXIS_HSCROLL);
                return event.getActionMasked() == MotionEvent.ACTION_SCROLL;
            }
        });
        // Klik tombolnya mengakhiri proses: status 0 kalau activity sudah dibuat ulang karena
        // resize dan ketikan serta gulirannya sampai, 4 kalau tidak. Tanpa klik prosesnya berhenti sendiri dengan status 3.
        findViewById(getResources().getIdentifier("press", "id", getPackageName()))
                .setOnClickListener(new View.OnClickListener() {
                    @Override
                    public void onClick(View view) {
                        ((Button) view).setText("Ditekan");
                        android.util.Log.i("uji", "teks [" + field.getText() + "] guliran " + scrolled[0] + " " + scrolled[1]);
                        final boolean received = restored
                                && getResources().getConfiguration().screenHeightDp == 720
                                && field.getText().toString().equals("a")
                                        // Layout ikut tersusun ulang, jadi hurufnya tergambar.
                                        && field.getLayout().getLineEnd(0) == 1
                                        && scrolled[0] == -1
                                        && scrolled[1] == 1;
                        // Sesudah teksnya tergambar.
                        view.postDelayed(new Runnable() {
                            @Override
                            public void run() {
                                System.exit(received ? 0 : 4);
                            }
                        }, 500);
                    }
                });
        new Handler().postDelayed(new Runnable() {
            @Override
            public void run() {
                System.exit(3);
            }
        }, 60000);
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

    /** PNG 2x2 di-decode, lalu digambar {@code ImageView} dengan perbesaran 10x. */
    private void drawImage() {
        byte[] png = {-119, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0, 114, -74, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, -100, 99, -8, -49, -64, -16, 31, 12, -127, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, -96, -37, 119, 0, 0, 0, 0, 73, 69, 78, 68, -82, 66, 96, -126};
        Bitmap decoded = BitmapFactory.decodeByteArray(png, 0, png.length);
        System.out.println(decoded.getWidth() + "x" + decoded.getHeight() + " "
                + Integer.toHexString(decoded.getPixel(0, 0)) + " "
                + Integer.toHexString(decoded.getPixel(1, 1)));
        ImageView image = new ImageView(this);
        image.setScaleType(ImageView.ScaleType.FIT_XY);
        image.setImageBitmap(decoded);
        image.measure(View.MeasureSpec.makeMeasureSpec(20, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(20, View.MeasureSpec.EXACTLY));
        image.layout(0, 0, 20, 20);
        Bitmap bitmap = Bitmap.createBitmap(20, 20, Bitmap.Config.ARGB_8888);
        image.draw(new Canvas(bitmap));
        System.out.println(Integer.toHexString(bitmap.getPixel(1, 1)) + " "
                + Integer.toHexString(bitmap.getPixel(18, 1)) + " "
                + Integer.toHexString(bitmap.getPixel(1, 18)));
    }

    /** Gambar dari resource, jalur {@code android:src}. */
    private void drawResource() {
        ImageView image = new ImageView(this);
        image.setImageResource(android.R.drawable.ic_dialog_info);
        int any = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED);
        image.measure(any, any);
        System.out.println(image.getMeasuredWidth() + "x" + image.getMeasuredHeight());
        image.layout(0, 0, image.getMeasuredWidth(), image.getMeasuredHeight());
        Bitmap bitmap = Bitmap.createBitmap(
                image.getWidth(), image.getHeight(), Bitmap.Config.ARGB_8888);
        image.draw(new Canvas(bitmap));
        int drawn = 0;
        for (int x = 0; x < bitmap.getWidth(); x++) {
            for (int y = 0; y < bitmap.getHeight(); y++) {
                if (bitmap.getPixel(x, y) != 0) {
                    drawn++;
                }
            }
        }
        System.out.println(drawn > 500);
    }

    /** Seluruh window seukuran layar ponsel. */
    private void drawScreen() {
        View decor = getWindow().getDecorView();
        // Lebarnya sengaja bukan lebar window: layout teks yang dibuat sebelum window terpasang
        // mengingat bahwa seleksi tidak didukung, jadi harus disusun ulang saat terpasang.
        decor.measure(View.MeasureSpec.makeMeasureSpec(340, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(640, View.MeasureSpec.EXACTLY));
        decor.layout(0, 0, 340, 640);
        Bitmap bitmap = Bitmap.createBitmap(360, 640, Bitmap.Config.ARGB_8888);
        decor.draw(new Canvas(bitmap));
        System.out.println(Integer.toHexString(bitmap.getPixel(2, 2)));
    }
}

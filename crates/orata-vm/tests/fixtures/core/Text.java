import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;

/** Metrik dan gambar teks dengan font sistem (P2-08). */
public class Text {
    public static void main(String[] args) {
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setTextSize(100);
        // Nilai Roboto di Android: -92.77 dan 24.41.
        System.out.println(Math.round(paint.ascent() * 100) + " " + Math.round(paint.descent() * 100));
        float one = paint.measureText("W");
        float two = paint.measureText("WW");
        System.out.println((one > 50 && one < 100) + " " + (Math.abs(two - 2 * one) < 0.01f));

        Bitmap bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        canvas.drawColor(Color.WHITE);
        paint.setColor(Color.BLACK);
        canvas.drawText("I", 0, 90, paint);
        // Tengah batang huruf "I", lalu sudut yang kosong.
        int middle = Math.round(paint.measureText("I") / 2);
        System.out.println(Integer.toHexString(bitmap.getPixel(middle, 50)));
        System.out.println(Integer.toHexString(bitmap.getPixel(99, 0)));
    }
}

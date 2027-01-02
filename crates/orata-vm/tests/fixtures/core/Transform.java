import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;

/** Transformasi, clip, dan {@code save}/{@code restore} di {@code Canvas} (P2-08). */
public class Transform {
    public static void main(String[] args) {
        Bitmap bitmap = Bitmap.createBitmap(10, 10, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        canvas.drawColor(Color.WHITE);
        Paint paint = new Paint();
        System.out.println(canvas.getWidth() + "x" + canvas.getHeight());

        System.out.println(canvas.save() + " " + canvas.getSaveCount());
        canvas.translate(2, 2);
        canvas.scale(2, 2);
        paint.setColor(Color.RED);
        canvas.drawRect(0, 0, 2, 2, paint);
        canvas.restore();
        System.out.println(canvas.getSaveCount());
        print(bitmap, 5, 5);
        print(bitmap, 6, 6);

        canvas.save();
        System.out.println(canvas.clipRect(0, 0, 5, 10));
        canvas.drawColor(Color.BLUE);
        canvas.restore();
        print(bitmap, 4, 8);
        print(bitmap, 5, 8);

        canvas.save();
        canvas.translate(10, 0);
        canvas.rotate(90);
        paint.setColor(Color.GREEN);
        canvas.drawRect(0, 0, 3, 2, paint);
        canvas.restore();
        print(bitmap, 9, 2);
        print(bitmap, 9, 3);

        canvas.save();
        canvas.save();
        System.out.println(canvas.clipRect(20, 20, 30, 30));
        canvas.restoreToCount(1);
        System.out.println(canvas.getSaveCount());
    }

    private static void print(Bitmap bitmap, int x, int y) {
        System.out.println(Integer.toHexString(bitmap.getPixel(x, y)));
    }
}

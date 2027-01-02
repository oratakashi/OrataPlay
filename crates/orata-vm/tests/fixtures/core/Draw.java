import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;

/** {@code Canvas} di atas bitmap (P2-08). */
public class Draw {
    public static void main(String[] args) {
        Bitmap bitmap = Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888);
        print(bitmap, 0, 0);
        Canvas canvas = new Canvas(bitmap);
        canvas.drawColor(Color.BLUE);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(Color.RED);
        paint.setAlpha(128);
        canvas.drawRect(1, 1, 3, 3, paint);
        print(bitmap, 0, 0);
        print(bitmap, 2, 2);
        System.out.println(bitmap.getWidth() + "x" + bitmap.getHeight());
    }

    private static void print(Bitmap bitmap, int x, int y) {
        System.out.println(Integer.toHexString(bitmap.getPixel(x, y)));
    }
}

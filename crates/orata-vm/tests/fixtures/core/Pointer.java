import android.graphics.Matrix;
import android.os.Parcel;
import android.view.MotionEvent;
import android.view.VelocityTracker;

/** {@code MotionEvent} dengan riwayat dan transformasi, dan {@code VelocityTracker} (IN-2). */
public class Pointer {
    public static void main(String[] args) throws Exception {
        // `VelocityTracker` menanyakan strateginya ke service input.
        Class.forName("orata.Services").getMethod("install").invoke(null);
        VelocityTracker tracker = VelocityTracker.obtain();
        // Diseret 10 piksel ke bawah tiap 10 ms, mulai dari (5, 100).
        MotionEvent event = MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 5, 100, 0);
        tracker.addMovement(event);
        event = MotionEvent.obtain(0, 10, MotionEvent.ACTION_MOVE, 5, 110, 0);
        event.addBatch(20, 5, 120, 1, 1, 0);
        event.addBatch(30, 5, 130, 1, 1, 0);
        tracker.addMovement(event);
        tracker.computeCurrentVelocity(1000);
        System.out.println(Math.round(tracker.getXVelocity()) + " "
                + Math.round(tracker.getYVelocity()));
        System.out.println(event.getHistorySize() + " " + event.getHistoricalEventTime(0) + " "
                + event.getHistoricalY(0) + " " + event.getEventTime() + " " + event.getY());

        Matrix matrix = new Matrix();
        matrix.setScale(2, 3);
        event.transform(matrix);
        event.offsetLocation(1, 1);
        System.out.println(event.getX() + " " + event.getY() + " " + event.getRawX() + " "
                + event.getRawY() + " " + event.getHistoricalY(0));

        Parcel parcel = Parcel.obtain();
        event.writeToParcel(parcel, 0);
        parcel.setDataPosition(0);
        MotionEvent read = MotionEvent.CREATOR.createFromParcel(parcel);
        System.out.println(read.getAction() + " " + read.getHistorySize() + " " + read.getX()
                + " " + read.getHistoricalY(0) + " " + read.getEventTime());

        System.out.println(MotionEvent.axisToString(MotionEvent.AXIS_HSCROLL) + " "
                + MotionEvent.axisFromString("AXIS_VSCROLL") + " "
                + MotionEvent.axisFromString("x"));
        tracker.recycle();
    }
}

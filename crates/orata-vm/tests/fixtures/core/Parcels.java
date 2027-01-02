import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import java.util.Arrays;

/** `android.os.Parcel` milik framework; `Parcels.txt` ditulis tangan. */
public class Parcels {
    public static void main(String[] args) {
        Parcel parcel = Parcel.obtain();
        parcel.writeInt(7);
        parcel.writeLong(-2L);
        parcel.writeFloat(1.5f);
        parcel.writeDouble(2.25);
        parcel.writeBoolean(true);
        parcel.writeString("halo");
        parcel.writeString(null);
        parcel.writeByteArray(new byte[] {1, 2, 3});
        parcel.writeIntArray(new int[] {4, 5});
        parcel.writeStringArray(new String[] {"a", null});
        System.out.println(parcel.dataSize() + " " + parcel.dataPosition());
        parcel.setDataPosition(0);
        System.out.println(parcel.readInt() + " " + parcel.readLong() + " " + parcel.readFloat() + " " + parcel.readDouble());
        System.out.println(parcel.readBoolean() + " " + parcel.readString() + " " + parcel.readString());
        System.out.println(Arrays.toString(parcel.createByteArray()) + " " + Arrays.toString(parcel.createIntArray()));
        System.out.println(Arrays.toString(parcel.createStringArray()));
        System.out.println(parcel.dataAvail() + " " + parcel.readInt());
        parcel.recycle();

        Bundle bundle = new Bundle();
        bundle.putString("nama", "orata");
        bundle.putInt("angka", 42);
        Parcel written = Parcel.obtain();
        written.writeBundle(bundle);
        byte[] bytes = written.marshall();
        Parcel copy = Parcel.obtain();
        copy.unmarshall(bytes, 0, bytes.length);
        copy.setDataPosition(0);
        Bundle read = copy.readBundle(Parcels.class.getClassLoader());
        System.out.println(read.getString("nama") + " " + read.getInt("angka") + " " + read.size());

        IBinder binder = new Binder();
        Parcel binders = Parcel.obtain();
        binders.writeStrongBinder(binder);
        binders.writeStrongBinder(null);
        System.gc();
        binders.setDataPosition(0);
        System.out.println((binders.readStrongBinder() == binder) + " " + binders.readStrongBinder());
        try {
            binders.marshall();
        } catch (RuntimeException error) {
            System.out.println("tidak bisa marshall");
        }

        Parcel token = Parcel.obtain();
        token.writeInterfaceToken("a.IFoo");
        token.setDataPosition(0);
        token.enforceInterface("a.IFoo");
        token.setDataPosition(0);
        try {
            token.enforceInterface("a.IBar");
        } catch (SecurityException error) {
            System.out.println("token ditolak");
        }

        Parcel files = Parcel.obtain();
        files.writeFileDescriptor(java.io.FileDescriptor.out);
        files.setDataPosition(0);
        System.out.println(files.hasFileDescriptors() + " " + (files.readFileDescriptor() != null));
    }
}

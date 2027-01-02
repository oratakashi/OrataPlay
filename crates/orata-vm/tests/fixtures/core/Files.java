import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.util.Arrays;

/** `java.io` atas file sungguhan, dengan path relatif terhadap folder kerja. */
public class Files {
    public static void main(String[] args) throws IOException {
        File dir = new File("uji");
        System.out.println(dir.exists() + " " + dir.mkdir() + " " + dir.mkdir() + " " + dir.isDirectory());
        File file = new File(dir, "a.txt");
        System.out.println(file.exists() + " " + file.length());
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write("halo".getBytes("UTF-8"));
        }
        try (FileOutputStream out = new FileOutputStream(file, true)) {
            out.write(" dunia".getBytes("UTF-8"));
        }
        System.out.println(file.exists() + " " + file.isFile() + " " + file.length());
        try (FileInputStream in = new FileInputStream(file)) {
            byte[] buffer = new byte[32];
            int read = in.read(buffer);
            System.out.println(new String(buffer, 0, read, "UTF-8"));
            System.out.println(in.read());
        }
        try (RandomAccessFile random = new RandomAccessFile(file, "rw")) {
            random.seek(5);
            System.out.println((char) random.read() + " " + random.getFilePointer() + " " + random.length());
            random.setLength(4);
            System.out.println(random.length());
        }
        File renamed = new File(dir, "b.txt");
        System.out.println(file.renameTo(renamed) + " " + file.exists() + " " + renamed.length());
        System.out.println(Arrays.toString(dir.list()));
        try {
            new FileInputStream(new File(dir, "tidak-ada"));
        } catch (FileNotFoundException error) {
            System.out.println("tidak ada");
        }
        System.out.println(dir.delete());
        System.out.println(renamed.delete() + " " + dir.delete() + " " + dir.exists());
    }
}

import android.icu.util.ULocale;
import java.io.FileInputStream;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;

/** File image yang dipetakan ke memori, dan data ICU yang dibaca dari sana (P2-07). */
public class Icu {
    private static final String DATA = "/apex/com.android.i18n/etc/icu/icudt78l.dat";

    public static void main(String[] args) throws Exception {
        try (FileInputStream file = new FileInputStream(DATA)) {
            FileChannel channel = file.getChannel();
            MappedByteBuffer data = channel.map(FileChannel.MapMode.READ_ONLY, 0, channel.size());
            // Kepala paket ICU: dua byte magic lalu, mulai byte 12, format "CmnD".
            System.out.println(Integer.toHexString(data.getShort(2) & 0xffff));
            System.out.println("" + (char) data.get(12) + (char) data.get(13)
                    + (char) data.get(14) + (char) data.get(15));
        }
        System.out.println(ULocale.addLikelySubtags(ULocale.forLanguageTag("id")).toLanguageTag());
    }
}

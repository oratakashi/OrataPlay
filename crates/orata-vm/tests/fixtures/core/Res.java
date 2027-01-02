import android.content.res.Resources;
import java.util.Arrays;

/** Resource framework; `Res.txt` ditulis dari `aapt2 dump resources framework-res.apk`. */
public class Res {
    public static void main(String[] args) {
        Resources res = Resources.getSystem();
        System.out.println(res.getString(android.R.string.ok) + " " + res.getString(android.R.string.cancel));
        System.out.println(res.getColor(android.R.color.holo_blue_light, null));
        System.out.println(res.getDimension(android.R.dimen.app_icon_size) + " " + res.getInteger(android.R.integer.config_shortAnimTime));
        System.out.println(Arrays.toString(res.getStringArray(android.R.array.emailAddressTypes)));
        System.out.println(res.getResourceName(android.R.string.ok));
        System.out.println(res.getIdentifier("cancel", "string", "android") == android.R.string.cancel);
        System.out.println(res.getBoolean(res.getIdentifier("config_sf_slowBlur", "bool", "android")));
        // Nama LineageOS diganti.
        for (String name : new String[] {"lineage_version", "permlab_writeSettings"}) {
            System.out.println(res.getString(res.getIdentifier(name, "string", "lineageos.platform")));
        }

        try {
            res.getString(0x7f000000);
        } catch (Resources.NotFoundException error) {
            System.out.println("tidak ada");
        }
    }
}

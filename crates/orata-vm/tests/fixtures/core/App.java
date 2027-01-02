import android.content.res.AssetManager;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import android.util.Xml;
import java.io.FileNotFoundException;
import java.io.InputStream;
import java.util.Arrays;
import org.xmlpull.v1.XmlPullParser;

/** Resource dan aset milik APK aplikasi (`fixtures/app`). */
public class App {
    private static final String PACKAGE = "com.contoh.app";

    public static void main(String[] args) throws Exception {
        AssetManager assets = AssetManager.class.newInstance();
        AssetManager.class.getMethod("addAssetPath", String.class).invoke(assets, "/data/app/base.apk");
        Resources resources = new Resources(assets, null, null);

        System.out.println(resources.getString(id(resources, "string", "greeting")));
        System.out.println(resources.getString(id(resources, "string", "ok")));
        System.out.println(Arrays.toString(resources.getStringArray(id(resources, "array", "fruits"))));
        System.out.println(resources.getDimension(id(resources, "dimen", "gap")));
        System.out.println(resources.getResourceName(id(resources, "style", "AppTheme")));

        // Style aplikasi dengan parent framework, dan atribut buatan aplikasi.
        Resources.Theme theme = resources.newTheme();
        theme.applyStyle(id(resources, "style", "AppTheme"), true);
        XmlResourceParser parser = resources.getLayout(id(resources, "layout", "main"));
        while (parser.next() != XmlPullParser.START_TAG) {}
        int badge = id(resources, "attr", "badge");
        int[] wanted = {android.R.attr.textColor, android.R.attr.text, android.R.attr.padding};
        TypedArray view = theme.obtainStyledAttributes(Xml.asAttributeSet(parser), wanted, 0, 0);
        System.out.println(Integer.toHexString(view.getColor(0, 0)) + " " + view.getString(1)
                + " " + view.getDimension(2, -1));
        TypedArray own = theme.obtainStyledAttributes(Xml.asAttributeSet(parser), new int[] {badge}, 0, 0);
        System.out.println(own.getString(0));
        System.out.println(theme.obtainStyledAttributes(new int[] {badge}).getString(0));

        // Folder akar juga berisi aset milik `framework-res`.
        java.util.List<String> root = Arrays.asList(assets.list(""));
        System.out.println(root.contains("data") + " " + root.contains("halo.txt"));
        System.out.println(Arrays.toString(assets.list("data")));
        try (InputStream in = assets.open("halo.txt")) {
            byte[] buffer = new byte[64];
            System.out.println(in.available() + " " + (char) in.read() + in.skip(4));
            int length = in.read(buffer);
            System.out.print(new String(buffer, 0, length));
            System.out.println(in.read(buffer));
        }
        try {
            assets.open("tidak-ada");
        } catch (FileNotFoundException e) {
            System.out.println("tidak ada: " + e.getMessage());
        }
    }

    private static int id(Resources resources, String type, String name) {
        return resources.getIdentifier(name, type, PACKAGE);
    }
}

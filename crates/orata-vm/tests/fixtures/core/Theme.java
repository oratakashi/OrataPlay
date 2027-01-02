import android.content.res.Resources;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import android.util.AttributeSet;
import android.util.TypedValue;
import android.util.Xml;
import org.xmlpull.v1.XmlPullParser;

/** Style dan tema framework; `Theme.txt` dicocokkan dengan `aapt2 dump resources`. */
public class Theme {
    public static void main(String[] args) throws Exception {
        Resources resources = Resources.getSystem();
        Resources.Theme theme = resources.newTheme();
        theme.applyStyle(android.R.style.Theme_Material_Light, true);
        TypedValue value = new TypedValue();

        int[] attributes = {
            android.R.attr.colorPrimary, android.R.attr.textColorPrimary,
            android.R.attr.listPreferredItemHeightSmall, android.R.attr.windowActionBar,
        };
        for (int attribute : attributes) {
            boolean found = theme.resolveAttribute(attribute, value, true);
            System.out.println(resources.getResourceEntryName(attribute) + " " + found + " "
                    + Integer.toHexString(value.type) + " " + value.coerceToString());
        }

        // Style lewat parent-nya.
        int[] wanted = {android.R.attr.textSize, android.R.attr.textColor};
        TypedArray text = theme.obtainStyledAttributes(android.R.style.TextAppearance_Material_Title, wanted);
        System.out.println(text.getDimension(0, -1) + " " + Integer.toHexString(text.getColor(1, 0)));
        text.recycle();

        // Atribut XML, lalu `?attr` dari XML dicari di tema.
        XmlResourceParser parser = resources.getXml(android.R.layout.simple_list_item_1);
        while (parser.next() != XmlPullParser.START_TAG) {}
        AttributeSet set = Xml.asAttributeSet(parser);
        int[] layout = {
            android.R.attr.textAppearance, android.R.attr.gravity, android.R.attr.id,
            android.R.attr.layout_width, android.R.attr.minHeight,
        };
        TypedArray view = theme.obtainStyledAttributes(set, layout, 0, 0);
        System.out.println(resources.getResourceName(view.getResourceId(0, 0)));
        System.out.println(view.getInt(1, -1) + " " + (view.getResourceId(2, 0) == android.R.id.text1)
                + " " + view.getLayoutDimension(3, 0) + " " + view.getDimension(4, -1)
                + " " + view.getIndexCount());
        view.recycle();

        // Tanpa tema: `?attr` dibiarkan.
        TypedArray plain = resources.obtainAttributes(set, layout);
        System.out.println(plain.peekValue(0).type + " " + plain.getInt(1, -1));
        plain.recycle();

        // Tema yang disalin tidak ikut berubah.
        Resources.Theme copy = resources.newTheme();
        copy.setTo(theme);
        theme.applyStyle(android.R.style.Theme_Material, true);
        for (Resources.Theme each : new Resources.Theme[] {theme, copy}) {
            each.resolveAttribute(android.R.attr.colorPrimary, value, true);
            System.out.println(Integer.toHexString(value.data));
        }

        // Style bawaan dipakai kalau XML tidak mengisi.
        TypedArray defaulted = theme.obtainStyledAttributes(
                null, new int[] {android.R.attr.textSize}, 0, android.R.style.TextAppearance_Material_Small);
        System.out.println(defaulted.getDimension(0, -1));
        defaulted.recycle();
    }
}

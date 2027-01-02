import android.content.res.Resources;
import android.content.res.XmlResourceParser;
import org.xmlpull.v1.XmlPullParser;

/** Layout framework lewat `XmlResourceParser`; `Xml.txt` dari `aapt2 dump xmltree`. */
public class Xml {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";

    public static void main(String[] args) throws Exception {
        print(android.R.layout.simple_list_item_1);
        print(android.R.layout.simple_list_item_2);
    }

    private static void print(int layout) throws Exception {
        XmlResourceParser parser = Resources.getSystem().getXml(layout);
        for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event == XmlPullParser.START_TAG) {
                System.out.println("buka " + parser.getName() + " " + parser.getDepth() + " " + parser.getLineNumber());
                for (int i = 0; i < parser.getAttributeCount(); i++) {
                    System.out.println("  " + parser.getAttributeName(i) + " " + Integer.toHexString(parser.getAttributeNameResource(i))
                            + " " + parser.getAttributeValue(i));
                }
                System.out.println("  " + Integer.toHexString(parser.getIdAttributeResourceValue(0))
                        + " " + parser.getAttributeResourceValue(ANDROID, "id", 0));
            } else if (event == XmlPullParser.END_TAG) {
                System.out.println("tutup " + parser.getName());
            }
        }
        parser.close();
    }
}

import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** `java.util.regex` di atas native VM; jawabannya dari JVM (P2-07). */
public class Patterns {
    public static void main(String[] args) {
        Matcher pair = Pattern.compile("(?<key>\\w+)=(\\d+)?").matcher("a=1, bb=, c=33");
        while (pair.find()) {
            System.out.println(pair.group("key") + " " + pair.group(2) + " " + pair.start()
                    + "-" + pair.end());
        }
        System.out.println(pair.groupCount());
        System.out.println(Pattern.matches("[a-c]+", "abcab") + " "
                + Pattern.matches("[a-c]+", "abd"));
        System.out.println(Pattern.compile("ab").matcher("abab").lookingAt());
        System.out.println("x1y22z".replaceAll("(\\d+)", "<$1>"));
        System.out.println(Arrays.toString("satu, dua ,tiga".split("\\s*,\\s*")));
        System.out.println(Pattern.compile("HALO", Pattern.CASE_INSENSITIVE)
                .matcher("halo dunia").find());
        Matcher region = Pattern.compile("^o.o$").matcher("xxoxoyy").region(2, 5);
        System.out.println(region.matches() + " " + region.find(0));
        System.out.println(Pattern.quote("a.b") + " " + "a.b".matches(Pattern.quote("a.b")));
    }
}

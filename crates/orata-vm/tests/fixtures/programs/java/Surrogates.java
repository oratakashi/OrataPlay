public class Surrogates {
    public static void main(String[] args) {
        String text = "a\uD83D\uDE00b\u00e9";
        System.out.println(text);
        System.out.println(text.length() + " " + text.codePointCount(0, text.length()));
        for (int i = 0; i < text.length(); i++) {
            System.out.print((int) text.charAt(i) + " ");
        }
        System.out.println();
        System.out.println(text.codePointAt(1) + " " + Character.isHighSurrogate(text.charAt(1)));
        String reversed = new StringBuilder(text).reverse().toString();
        System.out.println(reversed);
        System.out.println(new StringBuilder().appendCodePoint(0x1F680).append('!'));
        System.out.println(text.substring(1, 3));
        System.out.println(text.indexOf(0x1F600) + " " + text.indexOf('b'));
        System.out.println(String.valueOf(Character.toChars(65)) + " " + "\u4e16\u754c".toUpperCase());
    }
}

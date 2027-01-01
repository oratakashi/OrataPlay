public class Text {
    public static void main(String[] args) {
        String text = "  Satu, dua, tiga, dua  ";
        String t = text.trim();
        System.out.println("[" + t + "]");
        System.out.println(t.indexOf("dua") + " " + t.lastIndexOf("dua") + " " + t.indexOf("empat") + " " + t.indexOf('a', 2));
        System.out.println(t.replace("dua", "2").replace('a', 'o'));
        System.out.println(t.toUpperCase() + " " + t.toLowerCase());
        System.out.println(t.startsWith("Satu") + " " + t.endsWith("dua") + " " + t.contains("tiga") + " " + "".isEmpty());
        for (String part : t.split(",")) {
            System.out.println("<" + part + ">");
        }
        System.out.println("apel".compareTo("apa") + " " + "a".compareTo("ab") + " " + "ABC".equalsIgnoreCase("abc"));
        System.out.println(String.join("-", "x", "y", "z"));
        char[] chars = {'k', 'o', 'd', 'e', 'x'};
        System.out.println(new String(chars) + new String(chars, 1, 3) + new String() + new String("salin"));
        System.out.println(new String(new StringBuilder("dari builder")));
        System.out.println("ab".repeat(3));
        System.out.println(Integer.valueOf("123") + Long.valueOf(4) + " " + Character.toUpperCase('q') + Character.isDigit('7'));
    }
}

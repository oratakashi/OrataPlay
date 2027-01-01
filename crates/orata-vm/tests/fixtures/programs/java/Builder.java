public class Builder {
    public static void main(String[] args) {
        StringBuilder b = new StringBuilder("orata");
        b.insert(0, "halo ").append(' ').append(42).append(true).append(2.5).append((Object) null);
        System.out.println(b);
        b.setCharAt(0, 'H');
        b.delete(5, 10).deleteCharAt(b.length() - 1);
        System.out.println(b + " " + b.length() + " " + b.charAt(2) + " " + b.indexOf("42"));
        b.setLength(3);
        System.out.println("[" + b + "]");
        String s = null;
        System.out.println("nilai " + s + " " + 1 + 2 + " " + (1 + 2) + 'c' + 10L + 1.5f);
        System.out.println(String.valueOf(12) + String.valueOf(3L) + String.valueOf(false) + String.valueOf('z') + String.valueOf(new char[] {'o', 'k'}));
        StringBuilder long_ = new StringBuilder();
        // Cukup panjang supaya `charAt` yang kuadratik membuat tes kehabisan waktu.
        for (int i = 0; i < 100_000; i++) {
            long_.append(i % 10);
        }
        System.out.println(long_.length() + " " + long_.toString().hashCode());
    }
}

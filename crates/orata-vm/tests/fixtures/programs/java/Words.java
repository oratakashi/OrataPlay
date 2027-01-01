public class Words {
    static String caesar(String text, int shift) {
        StringBuilder out = new StringBuilder();
        for (char c : text.toCharArray()) {
            if (Character.isLowerCase(c)) {
                out.append((char) ('a' + (c - 'a' + shift) % 26));
            } else if (Character.isUpperCase(c)) {
                out.append((char) ('A' + (c - 'A' + shift) % 26));
            } else {
                out.append(c);
            }
        }
        return out.toString();
    }

    public static void main(String[] args) {
        String secret = caesar("Halo, Dunia 2027!", 3);
        System.out.println(secret + " " + caesar(secret, 23));
        for (String word : "katak rumah malam a".split(" ")) {
            System.out.println(word + " " + new StringBuilder(word).reverse().toString().equals(word));
        }
        int[] counts = new int[128];
        String sample = "mississippi";
        for (int i = 0; i < sample.length(); i++) {
            counts[sample.charAt(i)]++;
        }
        for (char c = 'a'; c <= 'z'; c++) {
            if (counts[c] > 0) {
                System.out.print(c + "=" + counts[c] + " ");
            }
        }
        System.out.println();
        System.out.println(Character.isLetterOrDigit('_') + " " + Character.isWhitespace('\t') + " " + Character.digit('F', 16));
    }
}

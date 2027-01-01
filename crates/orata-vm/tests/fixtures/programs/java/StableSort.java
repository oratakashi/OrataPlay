import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class StableSort {
    public static void main(String[] args) {
        List<String> items = new ArrayList<>();
        for (int i = 0; i < 60; i++) {
            items.add("k" + (i * 37 % 7) + "-" + i);
        }
        items.sort((a, b) -> a.charAt(1) - b.charAt(1));
        System.out.println(items);
        int[] numbers = {5, -3, 9, 0, 5, Integer.MIN_VALUE, Integer.MAX_VALUE};
        Arrays.sort(numbers);
        System.out.println(Arrays.toString(numbers));
        String[] words = {"delta", "alfa", "Charlie", "bravo"};
        Arrays.sort(words);
        System.out.println(Arrays.toString(words));
        long[] big = {3L, -1L, 2L};
        Arrays.sort(big);
        System.out.println(Arrays.toString(big) + " " + Arrays.equals(big, new long[] {-1, 2, 3}) + " " + Arrays.hashCode(big));
    }
}

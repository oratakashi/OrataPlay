public class Labels {
    public static void main(String[] args) {
        int count = 0;
        outer:
        for (int n = 2; n < 200; n++) {
            for (int d = 2; d * d <= n; d++) {
                if (n % d == 0) {
                    continue outer;
                }
            }
            count++;
            if (count <= 5) {
                System.out.println("prima " + n);
            }
        }
        System.out.println(count);
        int i = 0;
        do {
            i += 3;
        } while (i < 20);
        System.out.println(i);
        int[][] grid = new int[5][7];
        for (int r = 0; r < grid.length; r++) {
            for (int c = 0; c < grid[r].length; c++) {
                grid[r][c] = r * c;
            }
        }
        search:
        for (int[] row : grid) {
            for (int value : row) {
                if (value > 7) {
                    System.out.println("ketemu " + value);
                    break search;
                }
            }
        }
        long a = 0, b = 1;
        for (int k = 0; k < 80; k++) {
            long next = a + b;
            a = b;
            b = next;
        }
        System.out.println(a);
        System.out.println(i > 10 ? i > 20 ? "besar" : "sedang" : "kecil");
    }
}

public class Casts {
    public static void main(String[] args) {
        Object[] things = {"teks", 1, 2L, 'c', 2.5, new int[] {1, 2, 3}, null, true};
        for (Object thing : things) {
            if (thing instanceof String) {
                System.out.println("String " + thing);
            } else if (thing instanceof Integer) {
                System.out.println("Integer " + thing);
            } else if (thing instanceof Number) {
                System.out.println("Number " + thing);
            } else if (thing instanceof int[]) {
                System.out.println("int[] " + ((int[]) thing).length);
            } else {
                System.out.println("lain " + thing);
            }
        }
        try {
            Integer wrong = (Integer) things[0];
            System.out.println(wrong);
        } catch (ClassCastException e) {
            System.out.println("cast gagal");
        }
        Object[] strings = new String[1];
        try {
            strings[0] = 1;
        } catch (ArrayStoreException e) {
            System.out.println("store gagal");
        }
        int[] original = {1, 2, 3};
        int[] copy = original.clone();
        copy[0] = 9;
        System.out.println(original[0] + " " + copy[0]);
        int[] shifted = {1, 2, 3, 4, 5};
        System.arraycopy(shifted, 0, shifted, 1, 4);
        for (int v : shifted) {
            System.out.print(v);
        }
        System.out.println();
        System.out.println(String.class.getName() + " " + int.class.getName() + " " + Casts.class.getSimpleName());
    }
}

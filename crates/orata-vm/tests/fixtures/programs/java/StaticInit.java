public class StaticInit {
    static class Parent {
        static {
            System.out.println("static Parent");
        }

        {
            System.out.println("blok Parent");
        }

        Parent() {
            System.out.println("ctor Parent, nilai " + value());
        }

        int value() {
            return 1;
        }
    }

    static class Child extends Parent {
        static {
            System.out.println("static Child");
        }

        static final String CONSTANT = "konstan";
        static int counter = 5;
        int field = 42;

        {
            System.out.println("blok Child, field " + field);
        }

        Child() {
            this("default");
            System.out.println("ctor Child()");
        }

        Child(String label) {
            super();
            System.out.println("ctor Child(" + label + ")");
        }

        @Override
        int value() {
            return field;
        }
    }

    public static void main(String[] args) {
        System.out.println(Child.CONSTANT);
        System.out.println("---");
        new Child();
        System.out.println("---");
        System.out.println(Child.counter);
    }
}

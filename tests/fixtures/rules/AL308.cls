// PMD: 3 fields, max is 15 (0)
public class Foo1 {
    Integer a1;
    Integer a2;
    Integer a3;
}
// PMD: 16 fields, bad (1)
public class Foo2 {  // expect: AL308
    Integer a1;
    Integer a2;
    Integer a3;
    Integer a4;
    Integer a5;
    Integer a6;
    Integer a7;
    Integer a8;
    Integer a9;
    Integer a10;
    Integer a11;
    Integer a12;
    Integer a13;
    Integer a14;
    Integer a15;
    Integer a16;
}
// PMD: 12 fields, but 6 in inner and 6 in outer (0)
public class Foo3 {
    Integer a1;
    Integer a2;
    Integer a3;
    Integer a4;
    Integer a5;
    Integer a6;
    public class Bar {
        Integer a7;
        Integer a8;
        Integer a9;
        Integer a10;
        Integer a11;
        Integer a12;
    }
}
// PMD: 2 inner classes, each with > 10 fields (2)
public class Foo4 {
    public class Bar1 {  // expect: AL308
        Integer b1;
        Integer b2;
        Integer b3;
        Integer b4;
        Integer b5;
        Integer b6;
        Integer b7;
        Integer b8;
        Integer b9;
        Integer b10;
        Integer b11;
        Integer b12;
        Integer b13;
        Integer b14;
        Integer b15;
        Integer b16;
    }
    public class Bar2 {  // expect: AL308
        Integer b1;
        Integer b2;
        Integer b3;
        Integer b4;
        Integer b5;
        Integer b6;
        Integer b7;
        Integer b8;
        Integer b9;
        Integer b10;
        Integer b11;
        Integer b12;
        Integer b13;
        Integer b14;
        Integer b15;
        Integer b16;
    }
}
// PMD: lots of static finals, those are ok (0)
public class Foo5 {
    public static final Integer a1 = 2;
    public static final Integer a2 = 2;
    public static final Integer a3 = 2;
    public static final Integer a4 = 2;
    public static final Integer a5 = 2;
    public static final Integer a6 = 2;
    public static final Integer a7 = 2;
    public static final Integer a8 = 2;
    public static final Integer a9 = 2;
    public static final Integer a10 = 2;
    public static final Integer a11 = 2;
    public static final Integer a12 = 2;
    public static final Integer a13 = 2;
    public static final Integer a14 = 2;
    public static final Integer a15 = 2;
    public static final Integer a16 = 2;
    public static final Integer a17 = 2;
}

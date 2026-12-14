public class AL303_class { // expect: AL303
    // 6 methods x 6 = 36, plus the static initializer (4) = 40: reported.
    static { if (a) { } if (b) { } if (c) { } }
    void m1(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m2(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m3(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m4(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m5(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m6(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
}

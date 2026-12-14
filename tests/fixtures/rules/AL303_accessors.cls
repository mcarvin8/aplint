public class AL303_accessors {
    // Property accessors are reported on their own (on the accessor) but, as in
    // PMD, don't count toward the class total: 6 x 6 = 36 here, not reported.
    public Integer big {
        get { // expect: AL303
            if (a && b && c && d && e && f && g && h && i) { }
            return 1;
        }
        set;
    }
    void m1(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m2(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m3(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m4(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m5(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
    void m6(Integer x) { if (x == 1 && x == 2 && x == 3 && x == 4 && x == 5) { } }
}

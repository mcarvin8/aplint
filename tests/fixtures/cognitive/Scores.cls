public class Scores {
    private Integer f = a ? 1 : 2;
    public Integer prop { get { if (a) { return 1; } return 2; } set; }
    static { if (a) { x = 1; } }
    public Scores(Map<String,Integer> m, List<String> l) { if (a) { x = 1; } }
    void ifOnly() { if (a) { x = 1; } }
    void ifElse() { if (a) { x = 1; } else { x = 2; } }
    void elseIf() { if (a) { x = 1; } else if (b) { x = 2; } else { x = 3; } }
    void elseIfNoElse() { if (a) { x = 1; } else if (b) { x = 2; } }
    void nested() { if (a) { for (Integer i = 0; i < 1; i++) { while (b) { x = 1; } } } }
    void noBraces() { if (a) x = 1; else if (b) x = 2; else x = 3; }
    void bools() { x = a && b && c; }
    void bools2() { x = a && b || c; }
    void bools3() { x = a && (b || c) && d; }
    void bools4() { x = a && !(b && c); }
    void carry() { if (a && b) { } else if (a && c) { } }
    void carry2() { if (a && b) x = 1; if (a && c) x = 2; }
    void ternary() { x = a ? (b ? 1 : 2) : 3; }
    void tryCatch() { try { x = 1; } catch (Exception e) { if (a) { x = 2; } } finally { x = 3; } }
    void sw() { switch on x { when 1 { if (a) { x = 1; } } when else { x = 2; } } }
    void rec() { rec(); if (a) { x = 1; } }
    void rec2() { other.rec2(); if (a) { x = 1; } }
    void doLoop() { do { x = 1; } while (a && b); }
    void forEach() { for (Account acc : accs) { if (a) { x = 1; } } }
    void lambdaLike() { if (a) { if (b) { if (c) { x = 1; } } } }
    void v_nb1() { if (a && b) x = 1; else if (c && d) {} }
    void v_nb2() { if (a && b) { } else if (c && d) {} }
    void v_nb3() { for (;a && b;) x = 1; while (c && d) {} }
    void v_nb4() { while (a && b) x = c && d; }
    void v_nb5() { if (a) x = b && c; else if (d && e) {} }
    void v_soql() { List<A> r = [SELECT Id FROM A WHERE x = :(a ? 1 : 2)]; }
    void v_nest() { x = a && b ? (c || d) : e; }
    void v_tryb() { try { x = a && b; } finally { y = c && d; } }
    void v_neg() { x = !a; y = b && c; }
    void v_Rec() { v_rec(); }
    void v_loopNb() { for (A z : l) if (a) {} }
    void v_sw() { switch on x { when 1 { y = a && b; } when else { y = c && d; } } }
    void v_th() { this.v_th(); if (a) {} }
    void f1() { for (A x : f1()) { if (a) {} } }
    void f2() { for (Integer i = f2(); i < 1; i++) { if (a) {} } }
    void f3() { for (Integer i = 0; i < f3(); i++) { if (a) {} } }
    void f4() { for (Integer i = 0; i < 1; i = f4()) { if (a) {} } }
    void f5() { while (f5() > 0) { if (a) {} } }
    void f6() { do { if (a) {} } while (f6() > 0); }
    void f7() { if (f7() > 0) { if (a) {} } }
    void f8() { x = f8() > 0 ? (a ? 1 : 2) : 3; }
    void f9() { switch on f9() { when 1 { if (a) {} } } }
    void f10() { try { if (a) {} } catch (Exception e) { f10(); if (b) {} } }
    void f11() { x = (f11() > 0) && (a ? 1 : 2) > 0; }
    void f12() { foo(f12(), a ? 1 : 2); }
    void f13() { f13(a ? 1 : 2); }
    void f14() { x.y(a ? 1 : 2).f14(); }
    void f15() { if (a) {} else if (f15() > 0) { if (b) {} } }
    void f16() { Integer i = f16() + (a ? 1 : 2); }
    void f17() { y = a ? f17() : (b ? 1 : 2); }
    Boolean f1 = a && b;
    Boolean f2 = c && d;
    Integer p2 { get { if (a) { if (b) {} } return 1; } set { if (a) {} } }
    { if (a) {} }
    Scores(Map< String ,  List<Integer>> m, string[] s, schema.SObjectType t, ID i) { if (a) {} }
    public class Inner {
        public inner() { if (a) { x = 1; } }
        void m() { if (a) { x = 1; } }
    }
    class Inner2 { void last() {} }
    Integer f3 = last();
}

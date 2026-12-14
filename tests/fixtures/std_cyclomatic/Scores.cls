public class P {
    Integer f = a ? 1 : 2;
    Integer prop { get { if (a) { return 1; } return 2; } set; }
    static { if (a) { x = 1; } }
    { if (a) { x = 1; } }
    public P() { if (a) { x = 1; } }
    void empty() { }
    void ifOnly() { if (a) { } }
    void ifElse() { if (a) { } else { } }
    void elseIf() { if (a) { } else if (b) { } else { } }
    void bools() { if (a && b || c) { } }
    void boolsOut() { x = a && b || c; }
    void boolsWhile() { while (a && b) { } }
    void boolsFor() { for (Integer i = 0; i < 1 && a; i++) { } }
    void boolsTernary() { x = a && b ? 1 : 2; }
    void boolsDo() { do { } while (a || b); }
    void cmp() { if (a == b) { } }
    void neg() { if (!(a && b)) { } }
    void loops() { for (A x : l) { } for (;;) { } while (a) { } do { } while (a); }
    void tryc() { try { } catch (Exception e) { } }
    void tryc2() { try { } catch (DmlException e) { } catch (Exception e) { } finally { } }
    void tryf() { try { } finally { } }
    void thr() { throw new X(); }
    void sw() { switch on x { when 1 { } when 2, 3 { } when else { } } }
    void tern() { x = a ? (b ? 1 : 2) : 3; }
    void ret() { return a && b; }
    void nestedBool() { if ((a && b) || (c && d)) { } }
    void ifBoolMethod() { if (foo(a && b)) { } }
    class Inner { void m() { if (a) { } } }
    interface I { void z(); }
    enum E { X }
    void cmpTernary() { if ((a ? b : c) == d) { } x = (e ? 1 : 2) > 0 || (f instanceof String ? g : h); y = i ? 1 : 2; }
    Integer q { // a comment in the accessor list
        get; set;
    }
    static { if (b) {} }
    Integer g = a ? 1 : 2;
    abstract void abs();
}

public class AL303 {
    void simple(Boolean a) { if (a) { } }
    void complex(Integer x, Boolean a, Boolean b) { // expect: AL303
        if (a && b) { }
        if (a || b) { }
        for (Integer i = 0; i < x; i++) { }
        while (a) { a = false; }
        String s = a ? 'y' : 'n';
        try { } catch (Exception e) { }
        switch on x { when 1 { } when 2 { } when else { } }
    }
}

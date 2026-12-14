public class AL304 { // expect: AL304
    void flat(Boolean a) {
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { }
    }
    void nested(Boolean a, Boolean b) { // expect: AL304
        for (Integer i = 0; i < 10; i++) {
            if (a && b) {
                while (a) {
                    if (b || a) {
                        x = a ? 1 : 2;
                    } else if (a) {
                        x = 3;
                    }
                }
            }
        }
    }
    void same(Boolean a) {
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { }
    }
    void again(Boolean a) {
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
        if (a) { } if (a) { } if (a) { } if (a) { }
    }
}

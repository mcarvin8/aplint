public class AL305 { // expect: AL305
    void decisions(Boolean a, List<Integer> l) { // expect: AL305
        if (a) { } else if (!a) { }
        for (Integer i : l) { }
        for (Integer i = 0; i < 1; i++) { }
        while (a) { }
        do { } while (a);
        Integer x = a ? 1 : 2;
        try { } catch (Exception e) { }
        if (a) { }
    }
    void notCounted(Boolean a, Boolean b) {
        // Boolean operators, switch, catch clauses and a ternary inside a comparison.
        if (a && b || (a ? b : a) == b) { }
        switch on 1 { when 1 { } when 2 { } when 3 { } when 4 { } when 5 { } when else { } }
        try { } catch (DmlException e) { } catch (QueryException e) { } catch (Exception e) { }
        if (a) { } if (a) { } if (a) { } if (a) { } if (a) { } if (a) { }
    }
}

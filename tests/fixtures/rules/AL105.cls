global class AL105 { // expect: AL105
    // Like PMD, nested types are not reported: the outer one already is.
    global interface Api { }
    global class Inner { }
    public class Ok { }
}

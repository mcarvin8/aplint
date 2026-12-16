class PageHelper {
    PageHelper(Integer ignored) {} // expect: AL310
    PageHelper(String used) { System.debug(used); }
    PageHelper(
        Boolean declaredOnAnotherLine
    ) {}
}

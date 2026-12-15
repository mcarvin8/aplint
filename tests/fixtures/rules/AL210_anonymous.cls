// Extra case, checked against PMD 7.30.0.
static final String TESTING_PROFILE = 'x';
Integer A_B = 1;
final Integer C = 2;
public static void m() { Integer L_L = 1; }  // expect: AL210
if (true) { Integer Z_Z = 1; }  // expect: AL210

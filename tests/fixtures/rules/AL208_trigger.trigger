// Extra case, checked against PMD 7.30.0.
trigger P4 on Account (before insert) {
    Integer BAD_LOCAL = 1;  // expect: AL208
    for (Account A : Trigger.new) {}
}

trigger AL303_trigger on Account (before insert) { // expect: AL303
    if (Trigger.isInsert) { x0(); }
    if (Trigger.isInsert) { x1(); }
    if (Trigger.isInsert) { x2(); }
    if (Trigger.isInsert) { x3(); }
    if (Trigger.isInsert) { x4(); }
    if (Trigger.isInsert) { x5(); }
    if (Trigger.isInsert) { x6(); }
    if (Trigger.isInsert) { x7(); }
    if (Trigger.isInsert) { x8(); }
}

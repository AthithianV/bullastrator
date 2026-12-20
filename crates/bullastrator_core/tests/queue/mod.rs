use bullastrator_core::services::queue::parse_queue_workers;

#[test]
fn parse_queue_workers_matches_unnamed_and_named_bullmq_clients() {
    let client_list = [
        "id=1 addr=10.0.0.5:50001 age=120 idle=1 flags=b db=0 name=bull:ZW1haWxz cmd=bzpopmin",
        "id=2 addr=10.0.0.6:50002 age=3600 idle=0 flags=b db=0 name=bull:ZW1haWxz:w:worker-a cmd=evalsha",
        "id=3 addr=10.0.0.7:50003 age=900 idle=5 flags=b db=1 name=bull:ZW1haWxz cmd=bzpopmin",
        "id=4 addr=10.0.0.8:50004 age=500 idle=0 flags=N db=0 name=bull:cGF5bWVudHM= cmd=bzpopmin",
        "id=5 addr=[::1]:63790 age=60 idle=0 flags=b db=0 name=bull:ZW1haWxz cmd=bzpopmin",
    ]
    .join("\n");

    let workers = parse_queue_workers(&client_list, "bull", "emails", 0);
    assert_eq!(workers.len(), 3);

    assert_eq!(workers[0].id, "2");
    assert_eq!(workers[0].ip, "10.0.0.6");
    assert_eq!(workers[0].port, "50002");
    assert_eq!(workers[0].age_secs, 3600);
    assert_eq!(workers[0].worker_name.as_deref(), Some("worker-a"));

    assert_eq!(workers[1].id, "1");
    assert_eq!(workers[1].worker_name, None);
    assert_eq!(workers[1].cmd, "bzpopmin");

    assert_eq!(workers[2].id, "5");
    assert_eq!(workers[2].ip, "::1");
    assert_eq!(workers[2].port, "63790");
}

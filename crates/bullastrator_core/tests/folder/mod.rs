use bullastrator_core::services::folder::{
    MAX_FOLDER_QUEUE_PAGE_SIZE, filter_and_paginate_queues,
};
use bullastrator_storage::models::Queue;

fn queue(name: &str) -> Queue {
    Queue {
        id: name.to_string(),
        connection_id: "conn-1".to_string(),
        queue_name: name.to_string(),
        role: None,
    }
}

#[test]
fn filters_and_paginates_folder_queues() {
    let queues = (0..12)
        .map(|i| {
            if i % 2 == 0 {
                queue(&format!("email-queue-{i}"))
            } else {
                queue(&format!("billing-queue-{i}"))
            }
        })
        .collect::<Vec<_>>();

    let (page, total, limit, offset) =
        filter_and_paginate_queues(queues.clone(), None, Some(5), Some(5));
    assert_eq!(total, 12);
    assert_eq!(limit, 5);
    assert_eq!(offset, 5);
    assert_eq!(page.len(), 5);
    assert_eq!(page[0].queue_name, "billing-queue-5");

    let (filtered, filtered_total, _, _) =
        filter_and_paginate_queues(queues, Some(" EMAIL ".to_string()), Some(2), Some(2));
    assert_eq!(filtered_total, 6);
    assert_eq!(filtered.len(), 2);
    assert_eq!(filtered[0].queue_name, "email-queue-4");
    assert_eq!(filtered[1].queue_name, "email-queue-6");
}

#[test]
fn clamps_limit_and_handles_offset_past_end() {
    let queues = vec![queue("a"), queue("b")];
    let (page, total, limit, offset) =
        filter_and_paginate_queues(queues.clone(), None, Some(0), Some(0));
    assert_eq!(total, 2);
    assert_eq!(limit, 1);
    assert_eq!(offset, 0);
    assert_eq!(page.len(), 1);

    let (empty, total_empty, limit_clamped, _) =
        filter_and_paginate_queues(queues, None, Some(999), Some(10));
    assert_eq!(total_empty, 2);
    assert_eq!(limit_clamped, MAX_FOLDER_QUEUE_PAGE_SIZE);
    assert!(empty.is_empty());
}

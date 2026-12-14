getset! {
    #[derive(Debug, Default, PartialEq)]
    pub struct Sample {
        by_ref: Vec<u32>,
        by_copy: i32 => copy,
        by_clone: String => clone,
    }
}

fn sample() -> Sample {
    Sample::new(vec![1, 2], 5, "hello".to_string())
}

#[test]
fn new_assigns_fields_in_order() {
    let value = sample();

    assert_eq!(value.by_ref, vec![1, 2]);
    assert_eq!(value.by_copy, 5);
    assert_eq!(value.by_clone, "hello");
}

#[test]
fn getters_follow_the_requested_mode() {
    let value = sample();

    let borrowed: &Vec<u32> = value.get_by_ref();
    let copied: i32 = value.get_by_copy();
    let cloned: String = value.get_by_clone();

    assert_eq!(borrowed, &vec![1, 2]);
    assert_eq!(copied, 5);
    assert_eq!(cloned, "hello");
}

#[test]
fn setters_overwrite_fields() {
    let mut value = sample();

    value.set_by_ref(vec![9]);
    value.set_by_copy(-1);
    value.set_by_clone("bye".to_string());

    assert_eq!(value, Sample::new(vec![9], -1, "bye".to_string()));
}

#[test]
fn struct_attributes_are_forwarded() {
    assert_eq!(Sample::default(), Sample::new(vec![], 0, String::new()));
}

#[test]
fn cloned_getter_does_not_alias_the_field() {
    let mut value = sample();
    let before = value.get_by_clone();

    value.set_by_clone("changed".to_string());

    assert_eq!(before, "hello");
    assert_eq!(value.get_by_clone(), "changed");
}

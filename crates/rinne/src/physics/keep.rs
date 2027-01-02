use super::types::{ColliderId, Contact, ContactBuf, CoreBuf, SensorBuf, SensorKind};

pub(crate) fn keep_core(out: &mut CoreBuf, id: ColliderId) {
    let full = out.len() == out.capacity();
    if full && id >= out[out.len() - 1] {
        return;
    }
    if full {
        out.pop();
    }
    out.push(id);
    out.sort_unstable();
}

pub(crate) fn keep_contact(out: &mut ContactBuf, hit: Contact) {
    let full = out.len() == out.capacity();
    if full && hit.collider >= out[out.len() - 1].collider {
        return;
    }
    if full {
        out.pop();
    }
    out.push(hit);
    out.sort_unstable_by_key(|item| item.collider);
}

pub(crate) fn keep_sensor(out: &mut SensorBuf, hit: (ColliderId, SensorKind)) {
    let full = out.len() == out.capacity();
    if full && hit.0 >= out[out.len() - 1].0 {
        return;
    }
    if full {
        out.pop();
    }
    out.push(hit);
    out.sort_unstable_by_key(|item| item.0);
}

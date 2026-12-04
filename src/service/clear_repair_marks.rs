//! Sets every entry of the second flag table (`Service::repair_marks`) to off. What the marks
//! mean has not been worked out: the name is a reading.

use crate::service::owner::Service;

pub(crate) fn clear_repair_marks(service: &Service) {
    service.repair_marks.clear();
}

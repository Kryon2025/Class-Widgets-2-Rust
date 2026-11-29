#include "cw2-app/native/backend_factory.h"
#include "cw2-app/src/backend.cxxqt.h"

std::unique_ptr<cw2_app::ScheduleBackend> cw2_schedule_backend_new()
{
    return std::make_unique<cw2_app::ScheduleBackend>();
}

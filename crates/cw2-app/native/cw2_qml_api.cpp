#include "cw2_qml_api.h"

#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <commdlg.h>

#include <QClipboard>
#include <QCoreApplication>
#include <QCursor>
#include <QGuiApplication>
#include <QQuickItem>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QQuickWindow>
#include <QScreen>
#include <QSettings>
#include <QTimer>
#include <QUrl>
#include <QDir>
#include <QFileInfo>
#include <QFont>
#include <QLocale>
#include <QUrl>
#include <QUuid>

#include <algorithm>

#include "cw2-app/src/native_api.cxx.h"

namespace {

Cw2AppCentral* g_appCentral = nullptr;

QString rstr(const ::rust::String& value)
{
    return QString::fromUtf8(value.data(), static_cast<int>(value.size()));
}

QString rstr(::rust::Str value)
{
    return QString::fromUtf8(value.data(), static_cast<int>(value.size()));
}

::rust::Str rstrv(const QString& value, QByteArray& storage)
{
    storage = value.toUtf8();
    return ::rust::Str(storage.constData(), static_cast<size_t>(storage.size()));
}

QJsonObject parseObject(const QString& json)
{
    return QJsonDocument::fromJson(json.toUtf8()).object();
}

QVariantList parseArray(const QString& json)
{
    return QJsonDocument::fromJson(json.toUtf8()).array().toVariantList();
}

QString qmlDir()
{
    static QString cached;
    if (cached.isEmpty())
        cached = rstr(core_qml_dir());
    return cached;
}

QString assetsDir()
{
    static QString cached;
    if (cached.isEmpty())
        cached = rstr(core_assets_dir());
    return cached;
}

/// Serialize a QML QVariant into JSON text the config store can parse.
QString variantToJsonText(const QVariant& value)
{
    const QJsonValue json = QJsonValue::fromVariant(value);
    switch (json.type()) {
    case QJsonValue::Bool:
        return json.toBool() ? QStringLiteral("true") : QStringLiteral("false");
    case QJsonValue::Double: {
        const double number = json.toDouble();
        if (number == static_cast<double>(static_cast<qint64>(number)))
            return QString::number(static_cast<qint64>(number));
        return QString::number(number, 'g', 17);
    }
    case QJsonValue::String: {
        const QString dumped = QString::fromUtf8(
            QJsonDocument(QJsonArray{ json }).toJson(QJsonDocument::Compact));
        return dumped.mid(1, dumped.size() - 2);
    }
    case QJsonValue::Array:
        return QString::fromUtf8(QJsonDocument(json.toArray()).toJson(QJsonDocument::Compact));
    case QJsonValue::Object:
        return QString::fromUtf8(QJsonDocument(json.toObject()).toJson(QJsonDocument::Compact));
    default:
        return QStringLiteral("null");
    }
}

} // namespace

namespace {

/// Read a dotted path from configs.json.
QJsonValue configValue(const QString& path)
{
    QJsonValue current{ parseObject(rstr(core_config_json())) };
    for (const QString& part : path.split('.')) {
        if (!current.isObject())
            return {};
        current = current.toObject().value(part);
    }
    return current;
}

/// Write a dotted path in configs.json.
void setConfigValue(const QString& path, const QJsonValue& value)
{
    QByteArray pathStorage;
    QByteArray payloadStorage;
    const QString payload = variantToJsonText(value.toVariant());
    core_config_set(rstrv(path, pathStorage), rstrv(payload, payloadStorage));
}

} // namespace

// ---------------------------------------------------------------- Cw2Configs

Cw2Configs::Cw2Configs(QObject* parent)
    : QObject(parent)
{
    reloadFromCore();
    m_poll.setInterval(800);
    connect(&m_poll, &QTimer::timeout, this, &Cw2Configs::pollRevision);
    m_poll.start();
}

void Cw2Configs::reloadFromCore()
{
    m_data = parseObject(rstr(core_config_json())).toVariantMap();
    m_revision = core_config_revision();
}

void Cw2Configs::pollRevision()
{
    const quint64 revision = core_config_revision();
    if (revision == m_revision)
        return;
    m_revision = revision;
    reloadFromCore();
    emit dataChanged();
}

void Cw2Configs::set(const QString& path, const QVariant& value)
{
    const QString payload = variantToJsonText(value);
    QByteArray pathStorage;
    QByteArray payloadStorage;
    if (!core_config_set(rstrv(path, pathStorage), rstrv(payload, payloadStorage))) {
        qWarning("Cw2Configs::set failed: %s", qPrintable(path));
        return;
    }
    reloadFromCore();
    emit dataChanged();
}

bool Cw2Configs::isKeyLocked(const QString& path) const
{
    QByteArray storage;
    return core_config_is_locked(rstrv(path, storage));
}

// ------------------------------------------------------- Cw2ScheduleRuntime

Cw2ScheduleRuntime::Cw2ScheduleRuntime(QObject* parent)
    : QObject(parent)
{
    refresh();
    m_timer.setInterval(500);
    connect(&m_timer, &QTimer::timeout, this, &Cw2ScheduleRuntime::refresh);
    m_timer.start();
}

void Cw2ScheduleRuntime::refresh()
{
    m_snapshot = parseObject(rstr(core_runtime_json()));
    const QString status = currentStatus();
    const bool changed = status != m_lastStatus;
    m_lastStatus = status;
    emit updated();
    if (changed)
        emit currentsChanged(status);
}

QString Cw2ScheduleRuntime::currentTime() const { return m_snapshot.value("currentTime").toString(); }
QVariantMap Cw2ScheduleRuntime::currentDate() const { return m_snapshot.value("currentDate").toObject().toVariantMap(); }
int Cw2ScheduleRuntime::currentDayOfWeek() const { return m_snapshot.value("currentDayOfWeek").toInt(); }
int Cw2ScheduleRuntime::currentWeek() const { return m_snapshot.value("currentWeek").toInt(); }
int Cw2ScheduleRuntime::currentWeekOfCycle() const { return m_snapshot.value("currentWeekOfCycle").toInt(); }
QVariantList Cw2ScheduleRuntime::subjects() const { return m_snapshot.value("subjects").toArray().toVariantList(); }
QVariantMap Cw2ScheduleRuntime::scheduleMeta() const { return m_snapshot.value("scheduleMeta").toObject().toVariantMap(); }
QVariantList Cw2ScheduleRuntime::currentDayEntries() const { return m_snapshot.value("currentDayEntries").toArray().toVariantList(); }
QVariantMap Cw2ScheduleRuntime::currentEntry() const { return m_snapshot.value("currentEntry").toObject().toVariantMap(); }
QVariantList Cw2ScheduleRuntime::nextEntries() const { return m_snapshot.value("nextEntries").toArray().toVariantList(); }
int Cw2ScheduleRuntime::timeOffset() const { return m_snapshot.value("timeOffset").toInt(); }
QVariantMap Cw2ScheduleRuntime::remainingTime() const { return m_snapshot.value("remainingTime").toObject().toVariantMap(); }
double Cw2ScheduleRuntime::progress() const { return m_snapshot.value("progress").toDouble(); }
QString Cw2ScheduleRuntime::currentStatus() const { return m_snapshot.value("currentStatus").toString(QStringLiteral("free")); }
QVariantMap Cw2ScheduleRuntime::currentSubject() const { return m_snapshot.value("currentSubject").toObject().toVariantMap(); }
QString Cw2ScheduleRuntime::currentTitle() const { return m_snapshot.value("currentTitle").toString(); }

// ------------------------------------------------------- Cw2ScheduleIO

Cw2ScheduleIO::Cw2ScheduleIO(QObject* parent)
    : QObject(parent)
{
}

namespace {
using GetOpenFileNameWFn = BOOL(WINAPI*)(LPOPENFILENAMEW);
using GetSaveFileNameWFn = BOOL(WINAPI*)(LPOPENFILENAMEW);

GetOpenFileNameWFn openFileDialogFn()
{
    static GetOpenFileNameWFn fn = []() -> GetOpenFileNameWFn {
        HMODULE module = LoadLibraryW(L"comdlg32.dll");
        return module ? reinterpret_cast<GetOpenFileNameWFn>(GetProcAddress(module, "GetOpenFileNameW"))
                      : nullptr;
    }();
    return fn;
}

GetSaveFileNameWFn saveFileDialogFn()
{
    static GetSaveFileNameWFn fn = []() -> GetSaveFileNameWFn {
        HMODULE module = LoadLibraryW(L"comdlg32.dll");
        return module ? reinterpret_cast<GetSaveFileNameWFn>(GetProcAddress(module, "GetSaveFileNameW"))
                      : nullptr;
    }();
    return fn;
}

QString pickOpenFile(const QString& filter, const QString& title)
{
    wchar_t buffer[4096] = { 0 };
    OPENFILENAMEW dialog = { 0 };
    dialog.lStructSize = sizeof(dialog);
    dialog.hwndOwner = GetActiveWindow();
    dialog.lpstrFilter = reinterpret_cast<LPCWSTR>(filter.utf16());
    dialog.lpstrFile = buffer;
    dialog.nMaxFile = 4096;
    dialog.lpstrTitle = reinterpret_cast<LPCWSTR>(title.utf16());
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    const auto fn = openFileDialogFn();
    if (!fn || !fn(&dialog))
        return {};
    return QString::fromWCharArray(buffer);
}

QString pickSaveFile(const QString& filter, const QString& title, const QString& defaultName)
{
    wchar_t buffer[4096] = { 0 };
    const int length = qMin(defaultName.size(), 4095);
    defaultName.left(length).toWCharArray(buffer);
    OPENFILENAMEW dialog = { 0 };
    dialog.lStructSize = sizeof(dialog);
    dialog.hwndOwner = GetActiveWindow();
    dialog.lpstrFilter = reinterpret_cast<LPCWSTR>(filter.utf16());
    dialog.lpstrFile = buffer;
    dialog.nMaxFile = 4096;
    dialog.lpstrTitle = reinterpret_cast<LPCWSTR>(title.utf16());
    dialog.lpstrDefExt = L"yaml";
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    const auto fn = saveFileDialogFn();
    if (!fn || !fn(&dialog))
        return {};
    return QString::fromWCharArray(buffer);
}
} // namespace

static QString formatForFile(const QString& file)
{
    return file.endsWith(QStringLiteral(".yaml"), Qt::CaseInsensitive)
            || file.endsWith(QStringLiteral(".yml"), Qt::CaseInsensitive)
        ? QStringLiteral("cses")
        : QStringLiteral("cw2");
}

int Cw2ScheduleIO::getImportMaxWeekCycle(const QString& file)
{
    QByteArray pathStorage;
    QByteArray formatStorage;
    return import_max_week_cycle(rstrv(file, pathStorage), rstrv(formatForFile(file), formatStorage));
}

QString Cw2ScheduleIO::selectImportFile(const QString& formatId)
{
    const bool cses = formatId.compare(QStringLiteral("cses"), Qt::CaseInsensitive) == 0;
    const QString filter = cses
        ? QStringLiteral("CSES (*.yaml *.yml);;All files (*)")
        : QStringLiteral("CW2 JSON (*.json);;All files (*)");
    return pickOpenFile(filter, QCoreApplication::translate("ScheduleSetupDialog", "Import Schedule"));
}

bool Cw2ScheduleIO::validateImportFile(const QString& file, const QString& formatId)
{
    QByteArray a, b;
    return import_validate(rstrv(file, a), rstrv(formatId, b));
}

bool Cw2ScheduleIO::importScheduleFile(const QString& file, const QString& formatId,
                                       const QString& name, const QString& startDate, int maxWeekCycle)
{
    QByteArray a, b, c, d;
    return import_schedule_file(rstrv(file, a), rstrv(formatId, b), rstrv(name, c),
                                rstrv(startDate, d), maxWeekCycle);
}

bool Cw2ScheduleIO::exportToCSES(const QString& filename)
{
    const QString source = rstr(core_data_dir()) + QStringLiteral("/configs/schedules/")
        + filename + QStringLiteral(".json");
    const QString target = pickSaveFile(
        QStringLiteral("CSES (*.yaml *.yml);;All files (*)"),
        QCoreApplication::translate("ExportScheduleDialog", "Export Schedule"),
        filename + QStringLiteral(".yaml"));
    if (target.isEmpty())
        return false;
    QByteArray a, b;
    return export_cses(rstrv(source, a), rstrv(target, b));
}

// ------------------------------------------------------- Cw2ScheduleManager

Cw2ScheduleManager::Cw2ScheduleManager(QObject* parent)
    : QObject(parent)
    , m_io(new Cw2ScheduleIO(this))
{
}

QString Cw2ScheduleManager::currentScheduleName() const
{
    return rstr(core_manager_current_name());
}

QVariantList Cw2ScheduleManager::schedules() const
{
    return parseArray(rstr(core_schedules_list_json()));
}

bool Cw2ScheduleManager::isReadonly(const QString&) const
{
    return false;
}

void Cw2ScheduleManager::load(const QString& name)
{
    QByteArray storage;
    core_load_schedule(rstrv(name, storage));
    emit updated();
    emit schedulesChanged();
    emit scheduleSwitched(name);
}

void Cw2ScheduleManager::reload()
{
    core_manager_reload();
    emit updated();
    emit schedulesChanged();
}

bool Cw2ScheduleManager::save()
{
    return core_manager_save();
}

bool Cw2ScheduleManager::create(const QString& name, const QString& startDate, int maxWeekCycle)
{
    QByteArray n, d;
    const bool ok = core_manager_create(rstrv(name, n), rstrv(startDate, d), maxWeekCycle);
    if (ok) {
        emit updated();
        emit schedulesChanged();
        emit scheduleSwitched(name);
    }
    return ok;
}

bool Cw2ScheduleManager::deleteSchedule(const QString& name)
{
    QJsonArray names;
    names.append(name);
    const QString payload = QString::fromUtf8(QJsonDocument(names).toJson(QJsonDocument::Compact));
    QByteArray storage;
    const bool ok = core_manager_delete(rstrv(payload, storage));
    if (ok)
        emit schedulesChanged();
    return ok;
}

bool Cw2ScheduleManager::rename(const QString& oldName, const QString& newName)
{
    QByteArray a, b;
    const bool ok = core_manager_rename(rstrv(oldName, a), rstrv(newName, b));
    if (ok) {
        emit updated();
        emit schedulesChanged();
    }
    return ok;
}

bool Cw2ScheduleManager::duplicate(const QString& srcName, const QString& destName)
{
    QByteArray a, b;
    const bool ok = core_manager_duplicate_pair(rstrv(srcName, a), rstrv(destName, b));
    if (ok)
        emit schedulesChanged();
    return ok;
}

bool Cw2ScheduleManager::exportSchedule(const QString&, const QString&)
{
    return false;
}

bool Cw2ScheduleManager::checkNameExists(const QString& name)
{
    QByteArray storage;
    return core_manager_name_taken(rstrv(name, storage));
}

void Cw2ScheduleManager::openSchedulesFolder()
{
    core_open_schedules_folder();
}

static QString listPayload(const QVariantList& names)
{
    QJsonArray array;
    for (const QVariant& name : names)
        array.append(name.toString());
    return QString::fromUtf8(QJsonDocument(array).toJson(QJsonDocument::Compact));
}

bool Cw2ScheduleManager::duplicateSchedules(const QVariantList& names)
{
    const QString payload = listPayload(names);
    QByteArray storage;
    const bool ok = core_manager_duplicate(rstrv(payload, storage));
    if (ok)
        emit schedulesChanged();
    return ok;
}

bool Cw2ScheduleManager::deleteSchedules(const QVariantList& names)
{
    const QString payload = listPayload(names);
    QByteArray storage;
    const bool ok = core_manager_delete(rstrv(payload, storage));
    if (ok)
        emit schedulesChanged();
    return ok;
}

bool Cw2ScheduleManager::exportSchedules(const QVariantList& names, const QString& format)
{
    const QString payload = listPayload(names);
    QByteArray a, b;
    return core_manager_export(rstrv(payload, a), rstrv(format, b));
}

// ------------------------------------------------------------ Cw2Translator

Cw2Translator::Cw2Translator(QObject* parent)
    : QObject(parent)
{
    const QJsonObject root = parseObject(rstr(core_config_json()));
    m_language = root.value("locale").toObject().value("language").toString();
    if (m_language.isEmpty())
        m_language = QStringLiteral("zh_CN");
}

QString Cw2Translator::language() const { return m_language; }
QString Cw2Translator::getLanguage() const { return m_language; }

QString Cw2Translator::getSystemLanguage() const
{
    return QLocale::system().name();
}

void Cw2Translator::setLanguage(const QString& language)
{
    if (language == m_language)
        return;
    m_language = language;
    emit languageChanged();
}

// ---------------------------------------------------------- Cw2Notification

Cw2Notification::Cw2Notification(QObject* parent)
    : QObject(parent)
{
}

void Cw2Notification::notifyQmlReady() {}

void Cw2Notification::notify(const QVariantMap& payload)
{
    emit notified(payload);
}

void Cw2Notification::push(const QVariantMap& payload)
{
    emit notified(payload);
}

// ------------------------------------------------------- Cw2WidgetsBackend

Cw2WidgetsBackend::Cw2WidgetsBackend(QObject* parent)
    : QObject(parent)
{
}

// --------------------------------------------------------- Cw2UtilsBackend

namespace {
QStringList configuredShortcutIds()
{
    const QJsonObject root = parseObject(rstr(core_config_json()));
    const QJsonArray array = root.value("preferences").toObject().value("shortcuts").toArray();
    QStringList ids;
    for (const QJsonValue& value : array)
        ids.append(value.toString());
    return ids;
}

void writeShortcutIds(const QStringList& ids)
{
    QJsonArray array;
    for (const QString& id : ids)
        array.append(id);
    const QString payload = QString::fromUtf8(QJsonDocument(array).toJson(QJsonDocument::Compact));
    QByteArray pathStorage;
    QByteArray payloadStorage;
    core_config_set(rstrv(QStringLiteral("preferences.shortcuts"), pathStorage),
                    rstrv(payload, payloadStorage));
}
} // namespace

Cw2UtilsBackend::Cw2UtilsBackend(QObject* parent)
    : QObject(parent)
{
    auto entry = [this](const QString& id, const QString& name, const QString& icon, bool iconIsSource) {
        return QVariantMap{ { QStringLiteral("id"), id },
                            { QStringLiteral("name"), name },
                            { QStringLiteral("icon"), icon },
                            { QStringLiteral("iconIsSource"), iconIsSource },
                            { QStringLiteral("owner"), QStringLiteral("builtin") } };
    };
    const QString images = assetsDir() + QStringLiteral("/images/");
    m_catalog.append(entry(QStringLiteral("com.classwidgets.settings"),
                           QCoreApplication::translate("Shortcuts", "Settings"),
                           QUrl::fromLocalFile(images + QStringLiteral("icons/cw2_settings.png")).toString(),
                           true));
    m_catalog.append(entry(QStringLiteral("com.classwidgets.schedules"),
                           QCoreApplication::translate("Shortcuts", "Schedules"),
                           QUrl::fromLocalFile(images + QStringLiteral("icons/cw2_editor.png")).toString(),
                           true));
    m_catalog.append(entry(QStringLiteral("com.classwidgets.plugin-plaza"),
                           QCoreApplication::translate("Shortcuts", "Plugin Plaza"),
                           QUrl::fromLocalFile(images + QStringLiteral("icons/cw2_plugin.png")).toString(),
                           true));
    m_catalog.append(entry(QStringLiteral("com.classwidgets.reschedule-day"),
                           QCoreApplication::translate("Shortcuts", "Reschedule Day"),
                           QStringLiteral("ic_fluent_calendar_arrow_counterclockwise_20_regular"),
                           false));
    m_catalog.append(entry(QStringLiteral("com.classwidgets.class-swap"),
                           QCoreApplication::translate("Shortcuts", "Class Swap"),
                           QStringLiteral("ic_fluent_arrow_swap_20_regular"),
                           false));
}

QVariantList Cw2UtilsBackend::shortcuts() const
{
    QVariantList result;
    for (const QString& id : configuredShortcutIds()) {
        for (const QVariant& item : m_catalog) {
            const QVariantMap map = item.toMap();
            if (map.value(QStringLiteral("id")).toString() == id) {
                result.append(map);
                break;
            }
        }
    }
    return result;
}

QVariantList Cw2UtilsBackend::availableShortcuts() const
{
    const QStringList configured = configuredShortcutIds();
    QVariantList result;
    for (const QVariant& item : m_catalog) {
        const QVariantMap map = item.toMap();
        if (!configured.contains(map.value(QStringLiteral("id")).toString()))
            result.append(map);
    }
    return result;
}

bool Cw2UtilsBackend::executeShortcut(const QString& shortcutId)
{
    if (shortcutId == QStringLiteral("com.classwidgets.settings")) {
        core_open_window("settings");
        return true;
    }
    if (shortcutId == QStringLiteral("com.classwidgets.schedules")) {
        core_open_window("editor");
        return true;
    }
    if (shortcutId == QStringLiteral("com.classwidgets.plugin-plaza")) {
        core_open_window("plaza");
        return true;
    }
    if (shortcutId == QStringLiteral("com.classwidgets.reschedule-day")) {
        if (auto* central = qobject_cast<Cw2AppCentral*>(parent()))
            central->emitTrayShortcutRequested(shortcutId);
        return false;
    }
    return false;
}

bool Cw2UtilsBackend::setShortcutEnabled(const QString& shortcutId, bool enabled)
{
    QStringList ids = configuredShortcutIds();
    if (enabled) {
        if (!ids.contains(shortcutId))
            ids.append(shortcutId);
    } else {
        ids.removeAll(shortcutId);
    }
    writeShortcutIds(ids);
    emit shortcutsChanged();
    return true;
}

bool Cw2UtilsBackend::moveShortcutTo(const QString& shortcutId, int targetIndex)
{
    QStringList ids = configuredShortcutIds();
    const int from = ids.indexOf(shortcutId);
    if (from < 0)
        return false;
    const int to = qBound(0, targetIndex, static_cast<int>(ids.size()) - 1);
    if (from == to)
        return true;
    ids.move(from, to);
    writeShortcutIds(ids);
    emit shortcutsChanged();
    return true;
}

void Cw2UtilsBackend::copyToClipboard(const QString& text) const
{
    if (QGuiApplication::clipboard())
        QGuiApplication::clipboard()->setText(text);
}

bool Cw2UtilsBackend::autostartEnabled() const
{
    QSettings settings(QStringLiteral("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
                       QSettings::NativeFormat);
    return !settings.value(QStringLiteral("ClassWidgets2")).toString().isEmpty();
}

void Cw2UtilsBackend::setAutostart(bool enabled)
{
    QSettings settings(QStringLiteral("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
                       QSettings::NativeFormat);
    if (enabled) {
        const QString exe = QDir::toNativeSeparators(QCoreApplication::applicationFilePath());
        settings.setValue(QStringLiteral("ClassWidgets2"), QStringLiteral("\"%1\"").arg(exe));
    } else {
        settings.remove(QStringLiteral("ClassWidgets2"));
    }
    emit autostartChanged();
}

bool Cw2UtilsBackend::getNotificationsEnabled() const
{
    return configValue(QStringLiteral("notifications.enabled")).toBool(true);
}

void Cw2UtilsBackend::setNotificationsEnabled(bool enabled)
{
    setConfigValue(QStringLiteral("notifications.enabled"), QJsonValue(enabled));
}

double Cw2UtilsBackend::getGlobalVolume() const
{
    return configValue(QStringLiteral("notifications.volume")).toDouble(0.7);
}

void Cw2UtilsBackend::setGlobalVolume(double volume)
{
    setConfigValue(QStringLiteral("notifications.volume"), QJsonValue(volume));
}

QString Cw2UtilsBackend::getGlobalLevelSound(int level) const
{
    return configValue(QStringLiteral("notifications.level_sounds.%1").arg(level)).toString();
}

void Cw2UtilsBackend::playNotificationSoundLevel(int level)
{
    Q_UNUSED(level);
    // Qt Multimedia
    qWarning("playNotificationSoundLevel(%d): audio playback not wired yet", level);
}

void Cw2UtilsBackend::selectNotificationSound(int level)
{
    Q_UNUSED(level);
    qWarning("selectNotificationSound(%d): file dialog not wired yet", level);
}

QString Cw2UtilsBackend::licenseText() const
{
    return QStringLiteral("MIT License\n\nCopyright (c) Class Widgets contributors\n\n"
                          "Permission is hereby granted, free of charge, to any person obtaining a copy "
                          "of this software and associated documentation files (the \"Software\"), to deal "
                          "in the Software without restriction, including without limitation the rights "
                          "to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies.");
}

namespace {
struct ProviderDef {
    const char* id;
    const char* name;
    const char* icon;
};

const ProviderDef kProviders[] = {
    { "com.classwidgets.schedule.runtime.class", "Class Notifications", "ic_fluent_book_clock_20_regular" },
    { "com.classwidgets.schedule.runtime.activity", "Activity Notifications", "ic_fluent_broad_activity_feed_20_regular" },
    { "com.classwidgets.schedule.runtime.break", "Break Notifications", "ic_fluent_drink_coffee_20_regular" },
    { "com.classwidgets.schedule.runtime.free", "Free Time Notifications", "ic_fluent_person_running_20_regular" },
    { "com.classwidgets.schedule.runtime.preparation", "Preparation Bell", "ic_fluent_alert_urgent_20_regular" },
};
} // namespace

QVariantList Cw2UtilsBackend::notificationProviders() const
{
    const QVariantMap configs = configValue(QStringLiteral("notifications.providers")).toObject().toVariantMap();
    QVariantList list;
    for (const ProviderDef& def : kProviders) {
        const QString id = QString::fromUtf8(def.id);
        QVariantMap entry = configs.value(id).toMap();
        list.append(QVariantMap{
            { QStringLiteral("id"), id },
            { QStringLiteral("name"), QCoreApplication::translate("NotificationProviders", def.name) },
            { QStringLiteral("icon"), QString::fromUtf8(def.icon) },
            { QStringLiteral("enabled"), entry.value(QStringLiteral("enabled"), true) },
            { QStringLiteral("useSystemNotify"), entry.value(QStringLiteral("useSystemNotify"), true) },
            { QStringLiteral("useAppNotify"), entry.value(QStringLiteral("useAppNotify"), true) },
        });
    }
    return list;
}

static void updateProviderField(const QString& id, const QString& field, const QJsonValue& value)
{
    QVariantMap providers = configValue(QStringLiteral("notifications.providers")).toObject().toVariantMap();
    QVariantMap entry = providers.value(id).toMap();
    entry.insert(field, value.toVariant());
    providers.insert(id, entry);
    setConfigValue(QStringLiteral("notifications.providers"), QJsonValue::fromVariant(providers));
}

void Cw2UtilsBackend::setNotificationProviderEnabled(const QString& id, bool enabled)
{
    updateProviderField(id, QStringLiteral("enabled"), QJsonValue(enabled));
}

void Cw2UtilsBackend::setNotificationProviderSystemNotify(const QString& id, bool enabled)
{
    updateProviderField(id, QStringLiteral("useSystemNotify"), QJsonValue(enabled));
}

void Cw2UtilsBackend::setNotificationProviderAppNotify(const QString& id, bool enabled)
{
    updateProviderField(id, QStringLiteral("useAppNotify"), QJsonValue(enabled));
}

// -------------------------------------------------------- Cw2PluginManager

Cw2PluginManager::Cw2PluginManager(QObject* parent)
    : QObject(parent)
{
    loadPlugins();
}

void Cw2PluginManager::loadPlugins()
{
    m_plugins.clear();
    const QJsonArray enabled = configValue(QStringLiteral("plugins.enabled")).toArray();
    QStringList enabledIds;
    for (const QJsonValue& value : enabled)
        enabledIds.append(value.toString());

    m_plugins.append(QVariantMap{
        { QStringLiteral("id"), QStringLiteral("builtin.classwidgets.widgets") },
        { QStringLiteral("name"), QCoreApplication::translate("Plugins", "Built-in Widgets") },
        { QStringLiteral("author"), QStringLiteral("Class Widgets Official") },
        { QStringLiteral("version"), QStringLiteral("1.0.0") },
        { QStringLiteral("description"), QString() },
        { QStringLiteral("builtin"), true },
        { QStringLiteral("enabled"), true },
    });

    const QString dir = rstr(core_data_dir()) + QStringLiteral("/plugins");
    QDir pluginsDir(dir);
    for (const QFileInfo& info : pluginsDir.entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name)) {
        const QString metaPath = info.absoluteFilePath() + QStringLiteral("/cwplugin.json");
        if (!QFile::exists(metaPath))
            continue;
        QFile file(metaPath);
        if (!file.open(QIODevice::ReadOnly))
            continue;
        const QJsonObject meta = QJsonDocument::fromJson(file.readAll()).object();
        const QString id = meta.value("id").toString(info.fileName());
        m_plugins.append(QVariantMap{
            { QStringLiteral("id"), id },
            { QStringLiteral("name"), meta.value("name").toString(id) },
            { QStringLiteral("author"), meta.value("author").toString() },
            { QStringLiteral("version"), meta.value("version").toString() },
            { QStringLiteral("description"), meta.value("description").toString() },
            { QStringLiteral("builtin"), false },
            { QStringLiteral("enabled"), enabledIds.contains(id) },
        });
    }
}

void Cw2PluginManager::reload()
{
    loadPlugins();
    emit pluginsChanged();
}

QVariantList Cw2PluginManager::plugins() const
{
    return m_plugins;
}

bool Cw2PluginManager::isPluginEnabled(const QString& id) const
{
    const QJsonArray enabled = configValue(QStringLiteral("plugins.enabled")).toArray();
    for (const QJsonValue& value : enabled) {
        if (value.toString() == id)
            return true;
    }
    return false;
}

void Cw2PluginManager::setPluginEnabled(const QString& id, bool enabled)
{
    const QJsonArray current = configValue(QStringLiteral("plugins.enabled")).toArray();
    QStringList ids;
    for (const QJsonValue& value : current)
        ids.append(value.toString());
    if (enabled) {
        if (!ids.contains(id))
            ids.append(id);
    } else {
        ids.removeAll(id);
    }
    QJsonArray next;
    for (const QString& item : ids)
        next.append(item);
    setConfigValue(QStringLiteral("plugins.enabled"), QJsonValue(next));
    loadPlugins();
    emit pluginsChanged();
}

void Cw2PluginManager::openPluginFolder() const
{
    const QString dir = rstr(core_data_dir()) + QStringLiteral("/plugins");
    QDir().mkpath(dir);
    QDesktopServices::openUrl(QUrl::fromLocalFile(dir));
}

QVariantMap Cw2WidgetsBackend::getDateTime() const
{
    return parseObject(rstr(core_datetime_json())).toVariantMap();
}

// --------------------------------------------------------- Cw2WidgetsModel

Cw2WidgetsModel::Cw2WidgetsModel(Cw2WidgetsBackend* backend, QObject* parent)
    : QAbstractListModel(parent)
    , m_backend(backend)
{
    buildDefinitions();
    loadFromConfig();
}

void Cw2WidgetsModel::buildDefinitions()
{
    const QString base = qmlDir() + QStringLiteral("/widgets/");
    auto add = [this, &base](const QString& id, const QString& name, const QString& file,
                             const QVariantMap& defaults, const QString& settingsFile) {
        QVariantMap definition;
        definition.insert(QStringLiteral("id"), id);
        definition.insert(QStringLiteral("name"), name);
        definition.insert(QStringLiteral("qml_path"), QUrl::fromLocalFile(base + file).toString());
        definition.insert(QStringLiteral("backend_obj"), QVariant::fromValue<QObject*>(m_backend));
        definition.insert(QStringLiteral("default_settings"), defaults);
        definition.insert(QStringLiteral("settings_qml"),
                          settingsFile.isEmpty() ? QString()
                                                 : QUrl::fromLocalFile(base + settingsFile).toString());
        m_definitions.insert(id, definition);
    };

    add(QStringLiteral("classwidgets.currentActivity"),
        QCoreApplication::translate("Widgets", "Current Activity"),
        QStringLiteral("currentActivity.qml"),
        { { QStringLiteral("display_mode"), QStringLiteral("alternate") },
          { QStringLiteral("alternate_interval"), 3 } },
        QStringLiteral("settings/currentActivity.qml"));
    add(QStringLiteral("classwidgets.time"),
        QCoreApplication::translate("Widgets", "Time"),
        QStringLiteral("Time.qml"), {}, QString());
    add(QStringLiteral("classwidgets.eventCountdown"),
        QCoreApplication::translate("Widgets", "Event Countdown"),
        QStringLiteral("eventCountdown.qml"), {}, QString());
    add(QStringLiteral("classwidgets.upcomingActivities"),
        QCoreApplication::translate("Widgets", "Upcoming Activities"),
        QStringLiteral("upcomingActivities.qml"),
        { { QStringLiteral("marquee"), true },
          { QStringLiteral("max_activities"), 5 },
          { QStringLiteral("full_name"), true } },
        QStringLiteral("settings/upcomingActivities.qml"));
    add(QStringLiteral("classwidgets.dynamicNotification"),
        QCoreApplication::translate("Widgets", "Dynamic Notification"),
        QStringLiteral("dynamicNotification.qml"), {}, QString());
    add(QStringLiteral("classwidgets.customText"),
        QCoreApplication::translate("Widgets", "Text"),
        QStringLiteral("Text.qml"),
        { { QStringLiteral("marquee"), false },
          { QStringLiteral("max_width"), 150 },
          { QStringLiteral("text"), QString() } },
        QStringLiteral("settings/Text.qml"));
    add(QStringLiteral("classwidgets.overlay"),
        QCoreApplication::translate("Widgets", "Overlay"),
        QStringLiteral("overlay.qml"),
        { { QStringLiteral("interval_ms"), 5000 },
          { QStringLiteral("frame_mode"), QStringLiteral("max") },
          { QStringLiteral("show_switch_bar"), true } },
        QStringLiteral("settings/overlay.qml"));

    emit definitionChanged();
}

const QVariantMap* Cw2WidgetsModel::definition(const QString& typeId) const
{
    auto it = m_definitions.constFind(typeId);
    return it == m_definitions.constEnd() ? nullptr : &it.value();
}

void Cw2WidgetsModel::loadFromConfig()
{
    const QJsonObject root = parseObject(rstr(core_config_json()));
    const QJsonObject preferences = root.value("preferences").toObject();
    m_currentPreset = preferences.value("current_preset").toString();
    if (m_currentPreset.isEmpty())
        m_currentPreset = QStringLiteral("default");

    m_presets.clear();
    const QJsonObject presets = preferences.value("widgets_presets").toObject();
    for (auto it = presets.begin(); it != presets.end(); ++it)
        m_presets.insert(it.key(), it.value().toArray().toVariantList());

    if (m_presets.isEmpty() || !m_presets.contains(m_currentPreset)) {
        QVariantList fallback;
        fallback.append(QVariantMap{ { QStringLiteral("type_id"), QStringLiteral("classwidgets.time") },
                                     { QStringLiteral("instance_id"), QStringLiteral("8ee721ef-ab36-4c23-834d-2c666a6739a3") },
                                     { QStringLiteral("settings"), QVariantMap{} } });
        fallback.append(QVariantMap{ { QStringLiteral("type_id"), QStringLiteral("classwidgets.dynamicNotification") },
                                     { QStringLiteral("instance_id"), QStringLiteral("4ccfdd24-eac1-4be0-8a09-7271af818327") },
                                     { QStringLiteral("settings"), QVariantMap{} } });
        fallback.append(QVariantMap{ { QStringLiteral("type_id"), QStringLiteral("classwidgets.currentActivity") },
                                     { QStringLiteral("instance_id"), QStringLiteral("87985398-2844-4c9e-b27d-6ea81cd0a2c6") },
                                     { QStringLiteral("settings"), QVariantMap{} } });
        m_presets.insert(m_currentPreset, fallback);
    }

    beginResetModel();
    m_instances.clear();
    const QVariantList entries = m_presets.value(m_currentPreset);
    for (const QVariant& entry : entries) {
        const QVariantMap map = entry.toMap();
        const QString typeId = map.value(QStringLiteral("type_id")).toString();
        const QVariantMap* def = definition(typeId);
        if (!def)
            continue;
        Instance instance;
        instance.instanceId = map.value(QStringLiteral("instance_id")).toString();
        instance.typeId = typeId;
        instance.name = def->value(QStringLiteral("name")).toString();
        instance.icon = def->value(QStringLiteral("icon")).toString();
        instance.qmlPath = def->value(QStringLiteral("qml_path")).toString();
        instance.settingsQml = def->value(QStringLiteral("settings_qml")).toString();
        instance.widgetId = def->value(QStringLiteral("id")).toString();
        instance.backend = m_backend;
        instance.settings = def->value(QStringLiteral("default_settings")).toMap();
        const QVariantMap overrides = map.value(QStringLiteral("settings")).toMap();
        for (auto it = overrides.begin(); it != overrides.end(); ++it)
            instance.settings.insert(it.key(), it.value());
        m_instances.append(instance);
    }
    endResetModel();
    emit modelChanged();
}

int Cw2WidgetsModel::rowCount(const QModelIndex& parent) const
{
    if (parent.isValid())
        return 0;
    return static_cast<int>(m_instances.size());
}

QVariant Cw2WidgetsModel::data(const QModelIndex& index, int role) const
{
    if (!index.isValid() || index.row() >= m_instances.size())
        return {};
    const Instance& instance = m_instances.at(index.row());
    switch (role) {
    case InstanceIdRole:
        return instance.instanceId;
    case TypeIdRole:
        return instance.typeId;
    case NameRole:
        return instance.name;
    case IconRole:
        return instance.icon;
    case QmlPathRole:
        return instance.qmlPath;
    case BackendRole:
        return QVariant::fromValue<QObject*>(instance.backend);
    case SettingsRole:
        return instance.settings;
    case SettingsQmlRole:
        return instance.settingsQml;
    case WidgetIdRole:
        return instance.widgetId;
    default:
        return {};
    }
}

QHash<int, QByteArray> Cw2WidgetsModel::roleNames() const
{
    return {
        { InstanceIdRole, "instanceId" },
        { TypeIdRole, "typeId" },
        { NameRole, "name" },
        { IconRole, "icon" },
        { QmlPathRole, "qmlPath" },
        { BackendRole, "backendObj" },
        { SettingsRole, "settings" },
        { SettingsQmlRole, "settingsQml" },
        { WidgetIdRole, "widget_id" },
    };
}

QVariantMap Cw2WidgetsModel::presets() const
{
    QVariantMap result;
    for (auto it = m_presets.constBegin(); it != m_presets.constEnd(); ++it)
        result.insert(it.key(), it.value());
    return result;
}

QVariantMap Cw2WidgetsModel::definitions() const
{
    QVariantMap result;
    for (auto it = m_definitions.constBegin(); it != m_definitions.constEnd(); ++it)
        result.insert(it.key(), it.value());
    return result;
}

QVariantList Cw2WidgetsModel::definitionsList() const
{
    QVariantList result;
    for (auto it = m_definitions.constBegin(); it != m_definitions.constEnd(); ++it)
        result.append(it.value());
    return result;
}

void Cw2WidgetsModel::addInstance(const QString& typeId)
{
    const QVariantMap* def = definition(typeId);
    if (!def)
        return;
    Instance instance;
    instance.instanceId = QUuid::createUuid().toString(QUuid::WithoutBraces);
    instance.typeId = typeId;
    instance.name = def->value(QStringLiteral("name")).toString();
    instance.icon = def->value(QStringLiteral("icon")).toString();
    instance.qmlPath = def->value(QStringLiteral("qml_path")).toString();
    instance.settingsQml = def->value(QStringLiteral("settings_qml")).toString();
    instance.widgetId = def->value(QStringLiteral("id")).toString();
    instance.backend = m_backend;
    instance.settings = def->value(QStringLiteral("default_settings")).toMap();

    const int row = static_cast<int>(m_instances.size());
    beginInsertRows(QModelIndex(), row, row);
    m_instances.append(instance);
    endInsertRows();
    syncPreset();
    emit modelChanged();
}

void Cw2WidgetsModel::removeInstance(const QString& instanceId)
{
    for (int i = 0; i < m_instances.size(); ++i) {
        if (m_instances.at(i).instanceId != instanceId)
            continue;
        beginRemoveRows(QModelIndex(), i, i);
        m_instances.removeAt(i);
        endRemoveRows();
        syncPreset();
        emit modelChanged();
        return;
    }
}

void Cw2WidgetsModel::moveInstance(int fromIndex, int toIndex)
{
    if (fromIndex == toIndex || fromIndex < 0 || toIndex < 0
        || fromIndex >= m_instances.size() || toIndex >= m_instances.size())
        return;
    const int destination = toIndex < fromIndex ? toIndex : toIndex + 1;
    beginMoveRows(QModelIndex(), fromIndex, fromIndex, QModelIndex(), destination);
    m_instances.move(fromIndex, toIndex);
    endMoveRows();
    syncPreset();
    emit modelChanged();
}

void Cw2WidgetsModel::updateSettings(const QString& instanceId, const QVariantMap& settings)
{
    for (int i = 0; i < m_instances.size(); ++i) {
        if (m_instances.at(i).instanceId != instanceId)
            continue;
        for (auto it = settings.begin(); it != settings.end(); ++it)
            m_instances[i].settings.insert(it.key(), it.value());
        const QModelIndex index = this->index(i);
        emit dataChanged(index, index, { SettingsRole });
        syncPreset();
        emit modelChanged();
        return;
    }
}

void Cw2WidgetsModel::syncPreset()
{
    if (m_currentPreset.isEmpty())
        return;
    QVariantList entries;
    for (const Instance& instance : m_instances) {
        entries.append(QVariantMap{
            { QStringLiteral("type_id"), instance.typeId },
            { QStringLiteral("instance_id"), instance.instanceId },
            { QStringLiteral("settings"), instance.settings },
        });
    }
    m_presets.insert(m_currentPreset, entries);
}

void Cw2WidgetsModel::save_config()
{
    QJsonObject presets;
    for (auto it = m_presets.constBegin(); it != m_presets.constEnd(); ++it)
        presets.insert(it.key(), QJsonValue::fromVariant(it.value()));

    const QString presetsJson = QString::fromUtf8(
        QJsonDocument(presets).toJson(QJsonDocument::Compact));
    const QString presetJson = QString::fromUtf8(
        QJsonDocument(QJsonArray{ m_currentPreset }).toJson(QJsonDocument::Compact));
    const QString currentPresetValue = presetJson.mid(1, presetJson.size() - 2);

    QByteArray pathStorage;
    QByteArray valueStorage;
    core_config_set(rstrv(QStringLiteral("preferences.widgets_presets"), pathStorage),
                         rstrv(presetsJson, valueStorage));
    core_config_set(rstrv(QStringLiteral("preferences.current_preset"), pathStorage),
                         rstrv(currentPresetValue, valueStorage));
}

void Cw2WidgetsModel::load_preset(const QString& presetName)
{
    if (!m_presets.contains(presetName))
        return;
    m_currentPreset = presetName;
    beginResetModel();
    m_instances.clear();
    const QVariantList entries = m_presets.value(presetName);
    for (const QVariant& entry : entries) {
        const QVariantMap map = entry.toMap();
        const QString typeId = map.value(QStringLiteral("type_id")).toString();
        const QVariantMap* def = definition(typeId);
        if (!def)
            continue;
        Instance instance;
        instance.instanceId = map.value(QStringLiteral("instance_id")).toString();
        instance.typeId = typeId;
        instance.name = def->value(QStringLiteral("name")).toString();
        instance.icon = def->value(QStringLiteral("icon")).toString();
        instance.qmlPath = def->value(QStringLiteral("qml_path")).toString();
        instance.settingsQml = def->value(QStringLiteral("settings_qml")).toString();
        instance.widgetId = def->value(QStringLiteral("id")).toString();
        instance.backend = m_backend;
        instance.settings = def->value(QStringLiteral("default_settings")).toMap();
        const QVariantMap overrides = map.value(QStringLiteral("settings")).toMap();
        for (auto it = overrides.begin(); it != overrides.end(); ++it)
            instance.settings.insert(it.key(), it.value());
        m_instances.append(instance);
    }
    endResetModel();
    emit modelChanged();
}

void Cw2WidgetsModel::updatePreset(const QString& presetName, const QVariantList& entries)
{
    m_presets.insert(presetName, entries);
    if (presetName == m_currentPreset)
        load_preset(presetName);
    emit modelChanged();
}

void Cw2WidgetsModel::set_preset(const QString& presetName, const QVariantList& entries)
{
    m_presets.insert(presetName, entries);
}

// ----------------------------------------------------- Cw2ScheduleEditor

namespace {
const struct {
    const char* id;
    const char* name;
    const char* simplified;
    const char* icon;
    const char* color;
    bool local;
} kDefaultSubjects[] = {
    { "chinese", "Chinese", "CHN", "ic_fluent_book_20_regular", "#FF5722", true },
    { "math", "Mathematics", "Math", "ic_fluent_ruler_20_regular", "#3F51B5", true },
    { "english", "English", "Eng", "ic_fluent_text_list_abc_uppercase_ltr_20_filled", "#2196F3", true },
    { "politics", "Politics", "Civics", "ic_fluent_book_globe_20_regular", "#9C27B0", true },
    { "history", "History", "Hist", "ic_fluent_clock_20_regular", "#795548", true },
    { "physics", "Physics", "Phys", "ic_fluent_lightbulb_filament_20_regular", "#00BCD4", true },
    { "chemistry", "Chemistry", "Chem", "ic_fluent_hexagon_three_20_regular", "#4CAF50", true },
    { "biology", "Biology", "Bio", "ic_fluent_leaf_three_20_regular", "#8BC34A", true },
    { "geography", "Geography", "Geo", "ic_fluent_earth_20_regular", "#009688", true },
    { "music", "Music", "Mus", "ic_fluent_music_note_2_20_regular", "#E91E63", true },
    { "art", "Art", "Art", "ic_fluent_draw_shape_20_regular", "#F44336", true },
    { "psychology", "Psychology", "Psy", "ic_fluent_brain_sparkle_20_regular", "#FF9800", true },
    { "pe", "Physical Education", "PE", "ic_fluent_person_running_20_regular", "#CDDC39", false },
    { "it", "Information Technology", "IT", "ic_fluent_laptop_20_regular", "#607D8B", true },
    { "generaltech", "General Technology", "GenTech", "ic_fluent_wrench_settings_20_regular", "#FF9800", true },
    { "elective", "Elective", "Elective", "ic_fluent_sign_out_20_regular", "#9E9E9E", false },
    { "selfstudy", "Self Study", "Study", "ic_fluent_notebook_20_regular", "#607D8B", true },
    { "club", "Club", "Club", "ic_fluent_people_team_20_regular", "#673AB7", true },
    { "classmeeting", "Class Meeting", "Meeting", "ic_fluent_chat_20_regular", "#3F51B5", true },
    { "weeklytest", "Weekly Test", "Test", "ic_fluent_clipboard_20_regular", "#FF5722", true },
};

QString defaultSubjectsJson()
{
    QJsonArray array;
    for (const auto& item : kDefaultSubjects) {
        array.append(QJsonObject{
            { QStringLiteral("id"), QString::fromUtf8(item.id) },
            { QStringLiteral("name"), QCoreApplication::translate("Subjects", item.name) },
            { QStringLiteral("simplifiedName"),
              QCoreApplication::translate("SubjectsSimplified", item.simplified) },
            { QStringLiteral("icon"), QString::fromUtf8(item.icon) },
            { QStringLiteral("color"), QString::fromUtf8(item.color) },
            { QStringLiteral("isLocalClassroom"), item.local },
        });
    }
    return QString::fromUtf8(QJsonDocument(array).toJson(QJsonDocument::Compact));
}
} // namespace

Cw2ScheduleEditor::Cw2ScheduleEditor(QObject* parent)
    : QObject(parent)
{
    const QByteArray defaultsStorage = defaultSubjectsJson().toUtf8();
    editor_set_default_subjects(::rust::Str(defaultsStorage.constData(),
                                            static_cast<size_t>(defaultsStorage.size())));
    m_state = parseObject(rstr(editor_state_json())).toVariantMap();
    m_version = editor_version();
    m_timer.setInterval(120);
    connect(&m_timer, &QTimer::timeout, this, &Cw2ScheduleEditor::poll);
    m_timer.start();
}

void Cw2ScheduleEditor::poll()
{
    const quint64 version = editor_version();
    if (version == m_version && !m_state.isEmpty())
        return;
    m_version = version;
    m_state = parseObject(rstr(editor_state_json())).toVariantMap();
    emit updated();
    emit subjectsChanged();
    emit daysChanged();
    emit entriesChanged();
    emit metaChanged();
    emit overridesChanged();
    emit overridesRevisionChanged();
    emit dirtyChanged();
}

static QString toJsonArg(const QVariant& value)
{
    return variantToJsonText(value);
}

QString Cw2ScheduleEditor::addSubject(const QString& name, const QString& teacher, const QString& icon,
                                       const QString& color, const QString& location, bool isLocal)
{
    QByteArray a, b, c2, d, e;
    return rstr(editor_add_subject(rstrv(name, a), rstrv(teacher, b), rstrv(icon, c2),
                                   rstrv(color, d), rstrv(location, e), isLocal));
}

void Cw2ScheduleEditor::updateSubject(const QString& id, const QString& name, const QString& simplified,
                                      const QString& teacher, const QString& icon, const QString& color,
                                      const QString& location, bool isLocal)
{
    QByteArray a, b, c2, d, e, f, g;
    editor_update_subject(rstrv(id, a), rstrv(name, b), rstrv(simplified, c2), rstrv(teacher, d),
                          rstrv(icon, e), rstrv(color, f), rstrv(location, g), isLocal);
}

int Cw2ScheduleEditor::removeSubjects(const QVariantList& ids)
{
    QJsonArray array;
    for (const QVariant& id : ids)
        array.append(id.toString());
    const QString payload = QString::fromUtf8(QJsonDocument(array).toJson(QJsonDocument::Compact));
    QByteArray storage;
    return editor_remove_subjects(rstrv(payload, storage));
}

QString Cw2ScheduleEditor::addDay(const QVariant& dayOfWeek, const QVariant& weeks, const QString& date)
{
    const QString dowJson = toJsonArg(dayOfWeek);
    const QString weeksJson = toJsonArg(weeks);
    QByteArray a, b, c2;
    return rstr(editor_add_day(rstrv(dowJson, a), rstrv(weeksJson, b), rstrv(date, c2)));
}

void Cw2ScheduleEditor::updateDay(const QString& id, const QVariant& dayOfWeek, const QVariant& weeks,
                                  const QString& date)
{
    const QString dowJson = toJsonArg(dayOfWeek);
    const QString weeksJson = toJsonArg(weeks);
    QByteArray a, b, c2, d;
    editor_update_day(rstrv(id, a), rstrv(dowJson, b), rstrv(weeksJson, c2), rstrv(date, d));
}

void Cw2ScheduleEditor::removeDay(const QString& id)
{
    QByteArray storage;
    editor_remove_day(rstrv(id, storage));
}

QString Cw2ScheduleEditor::duplicateDay(const QString& id)
{
    QByteArray storage;
    return rstr(editor_duplicate_day(rstrv(id, storage)));
}

QString Cw2ScheduleEditor::addEntry(const QString& dayId, const QString& type, const QString& startTime,
                                    const QString& endTime, const QString& subjectId, const QString& title)
{
    QByteArray a, b, c2, d, e, f;
    return rstr(editor_add_entry(rstrv(dayId, a), rstrv(type, b), rstrv(startTime, c2),
                                 rstrv(endTime, d), rstrv(subjectId, e), rstrv(title, f)));
}

void Cw2ScheduleEditor::updateEntry(const QString& id, const QString& type, const QString& startTime,
                                    const QString& endTime, const QString& subjectId, const QString& title)
{
    QByteArray a, b, c2, d, e, f;
    editor_update_entry(rstrv(id, a), rstrv(type, b), rstrv(startTime, c2), rstrv(endTime, d),
                        rstrv(subjectId, e), rstrv(title, f));
}

void Cw2ScheduleEditor::removeEntry(const QString& id)
{
    QByteArray storage;
    editor_remove_entry(rstrv(id, storage));
}

QString Cw2ScheduleEditor::findOverride(const QString& entryId, const QVariant& dayOfWeek,
                                        const QVariant& weeks)
{
    const QString dowJson = toJsonArg(dayOfWeek);
    const QString weeksJson = toJsonArg(weeks);
    QByteArray a, b, c2;
    return rstr(editor_find_override(rstrv(entryId, a), rstrv(dowJson, b), rstrv(weeksJson, c2)));
}

bool Cw2ScheduleEditor::addOverride(const QString& entryId, const QVariant& dayOfWeek,
                                    const QVariant& weeks, const QString& subjectId, const QString& title)
{
    const QString dowJson = toJsonArg(dayOfWeek);
    const QString weeksJson = toJsonArg(weeks);
    QByteArray a, b, c2, d, e;
    return editor_add_override(rstrv(entryId, a), rstrv(dowJson, b), rstrv(weeksJson, c2),
                               rstrv(subjectId, d), rstrv(title, e));
}

bool Cw2ScheduleEditor::updateOverride(const QString& id, const QString& subjectId, const QString& title)
{
    QByteArray a, b, c2;
    return editor_update_override(rstrv(id, a), rstrv(subjectId, b), rstrv(title, c2));
}

bool Cw2ScheduleEditor::removeOverride(const QString& id)
{
    QByteArray storage;
    return editor_remove_override(rstrv(id, storage));
}

QString Cw2ScheduleEditor::subjectNameById(const QString& id)
{
    QByteArray storage;
    return rstr(editor_subject_name_by_id(rstrv(id, storage)));
}

QVariantList Cw2ScheduleEditor::getEffectiveEntries(int week)
{
    return parseArray(rstr(editor_effective_entries(week)));
}

QString Cw2ScheduleEditor::getOverrideTitle(const QString& entryId, const QVariant& week, int dayOfWeek)
{
    QByteArray storage;
    return rstr(editor_override_title(rstrv(entryId, storage), week.toInt(), dayOfWeek));
}

bool Cw2ScheduleEditor::setStartDate(const QString& date)
{
    QByteArray storage;
    return editor_set_start_date(rstrv(date, storage));
}

bool Cw2ScheduleEditor::setTimelineSettings(const QString& date, int maxWeeks)
{
    QByteArray storage;
    return editor_set_timeline_settings(rstrv(date, storage), maxWeeks);
}

QString Cw2ScheduleEditor::getStartDate()
{
    return rstr(editor_start_date());
}

bool Cw2ScheduleEditor::restoreDefaultSubjects()
{
    return editor_restore_default_subjects();
}

int Cw2ScheduleEditor::getMaxWeekCycle()
{
    return editor_max_week_cycle();
}

void Cw2ScheduleEditor::markSaved()
{
    editor_mark_saved();
}

bool Cw2ScheduleEditor::save()
{
    return editor_save();
}

bool Cw2ScheduleEditor::duplicateSchedules(const QVariantList& names)
{
    const QString payload = listPayload(names);
    QByteArray storage;
    return core_manager_duplicate(rstrv(payload, storage));
}

bool Cw2ScheduleEditor::exportSchedules(const QVariantList& names, const QString& format)
{
    const QString payload = listPayload(names);
    QByteArray a, b;
    return core_manager_export(rstrv(payload, a), rstrv(format, b));
}

bool Cw2ScheduleEditor::deleteSchedules(const QVariantList& names)
{
    const QString payload = listPayload(names);
    QByteArray storage;
    return core_manager_delete(rstrv(payload, storage));
}

// ------------------------------------------------------- Cw2ThemeManager

namespace {
QVariantMap themeEntry(const QString& id, const QString& name, const QString& color, const QString& path,
                       bool builtin)
{
    return QVariantMap{
        { QStringLiteral("id"), id },
        { QStringLiteral("name"), name },
        { QStringLiteral("color"), color },
        { QStringLiteral("_path"), path },
        { QStringLiteral("_type"), builtin ? QStringLiteral("builtin") : QStringLiteral("external") },
    };
}
} // namespace

Cw2ThemeManager::Cw2ThemeManager(QObject* parent)
    : QObject(parent)
{
}

QString Cw2ThemeManager::currentTheme() const
{
    const QString id = configValue(QStringLiteral("preferences.current_theme")).toString();
    return id.isEmpty() ? QStringLiteral("com.classwidgets.default") : id;
}

QVariantList Cw2ThemeManager::themes() const
{
    QVariantList list;
    list.append(themeEntry(QStringLiteral("com.classwidgets.default"),
                           QCoreApplication::translate("Themes", "Default"), QString(), QString(), true));

    const QString dir = rstr(core_data_dir()) + QStringLiteral("/themes");
    QDir themesDir(dir);
    const auto entries = themesDir.entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name);
    for (const QFileInfo& info : entries) {
        const QString metaPath = info.absoluteFilePath() + QStringLiteral("/theme.json");
        QString name = info.fileName();
        QString color;
        if (QFile::exists(metaPath)) {
            QFile file(metaPath);
            if (file.open(QIODevice::ReadOnly)) {
                const QJsonObject meta = QJsonDocument::fromJson(file.readAll()).object();
                if (!meta.value("name").toString().isEmpty())
                    name = meta.value("name").toString();
                color = meta.value("color").toString();
            }
        }
        list.append(themeEntry(info.fileName(), name, color, info.absoluteFilePath(), false));
    }
    return list;
}

QVariantMap Cw2ThemeManager::getThemeById(const QString& themeId) const
{
    const QVariantList list = themes();
    for (const QVariant& item : list) {
        const QVariantMap map = item.toMap();
        if (map.value(QStringLiteral("id")).toString() == themeId)
            return map;
    }
    return {};
}

QString Cw2ThemeManager::getAPIVersion() const
{
    return QStringLiteral("0.6.0");
}

bool Cw2ThemeManager::isBuiltinTheme(const QString& themeId) const
{
    return themeId == QStringLiteral("com.classwidgets.default");
}

bool Cw2ThemeManager::themeChange(const QString& themeId)
{
    if (themeId.isEmpty())
        return false;
    setConfigValue(QStringLiteral("preferences.current_theme"), QJsonValue(themeId));
    emit themeChanged();
    emit widgetsReadyToReload();
    emit themeReadyToReload();
    return true;
}

void Cw2ThemeManager::reload()
{
    emit themeChanged();
    emit widgetsReadyToReload();
    emit themeReadyToReload();
}

// -------------------------------------------------------- Cw2PathManager

Cw2PathManager::Cw2PathManager(QObject* parent)
    : QObject(parent)
{
}

QString Cw2PathManager::root(const QString& name) const
{
    return QUrl::fromLocalFile(QFileInfo(qmlDir()).absolutePath() + QStringLiteral("/") + name).toString();
}

QString Cw2PathManager::assets(const QString& name) const
{
    return QUrl::fromLocalFile(assetsDir() + QStringLiteral("/") + name).toString();
}

QString Cw2PathManager::qml(const QString& name) const
{
    return QUrl::fromLocalFile(qmlDir() + QStringLiteral("/ClassWidgets/") + name).toString();
}

QString Cw2PathManager::images(const QString& name) const
{
    return QUrl::fromLocalFile(assetsDir() + QStringLiteral("/images/") + name).toString();
}

// ------------------------------------------------------ Cw2WindowManager

Cw2WindowManager::Cw2WindowManager(QObject* parent)
    : QObject(parent)
{
}

void Cw2WindowManager::openSettings() { core_open_window("settings"); }
void Cw2WindowManager::closeSettings() { core_close_window("settings"); }
void Cw2WindowManager::openWhatsNew() { core_open_window("whatsnew"); }
void Cw2WindowManager::closeWhatsNew() { core_close_window("whatsnew"); }
void Cw2WindowManager::openPlaza() { core_open_window("plaza"); }
void Cw2WindowManager::closePlaza() { core_close_window("plaza"); }
void Cw2WindowManager::openEditor() { core_open_window("editor"); }
void Cw2WindowManager::closeEditor() { core_close_window("editor"); }
void Cw2WindowManager::closeClassSwap() {}
void Cw2WindowManager::closeThemeLoadError() {}
void Cw2WindowManager::reportThemeLoadFailure(const QString&) {}
void Cw2WindowManager::reportThemeLoadReady() {}

// --------------------------------------------------------- Cw2AppCentral

Cw2AppCentral::Cw2AppCentral(QObject* parent)
    : QObject(parent)
    , m_runtime(new Cw2ScheduleRuntime(this))
    , m_manager(new Cw2ScheduleManager(this))
    , m_editor(new Cw2ScheduleEditor(this))
    , m_translator(new Cw2Translator(this))
    , m_notification(new Cw2Notification(this))
{
}

QVariant Cw2AppCentral::getQFont(const QString& targetFont, const QString& fallbackFont) const
{
    QStringList families;
    for (const QString& family : { targetFont, fallbackFont }) {
        const QString trimmed = family.trimmed();
        if (!trimmed.isEmpty())
            families.append(trimmed);
    }
    QFont font;
    font.setFamilies(families);
    font.setStyleHint(QFont::SansSerif);
    return QVariant::fromValue(font);
}

void Cw2AppCentral::quit()
{
    core_quit();
}

void Cw2AppCentral::restart() {}

void Cw2AppCentral::toggleWidgetsEditMode() {}

void Cw2AppCentral::reportThemeLoadReady() {}

void Cw2AppCentral::reportThemeLoadFailure(const QString& themeId)
{
    qWarning("theme load failure: %s", qPrintable(themeId));
}

void Cw2AppCentral::openDebugger()
{
    core_open_window("debugger");
}

void Cw2AppCentral::emitTrayShortcutRequested(const QString& shortcutId)
{
    emit trayShortcutRequested(QVariant(shortcutId));
}

void Cw2AppCentral::emitTogglePanelAtCursor()
{
    emit togglePanel(QVariant(QCursor::pos()));
    // The quick panel is a plain window: bring it to the front and topmost so it
    // is not hidden behind fullscreen apps on classroom touch PCs.
    QTimer::singleShot(150, []() {
        const QString expected = QCoreApplication::translate("TrayPanel", "Quick Access Panel");
        for (QWindow* window : QGuiApplication::topLevelWindows()) {
            auto* quick = qobject_cast<QQuickWindow*>(window);
            if (!quick || quick->findChild<QObject*>("widgetsLoader"))
                continue;
            const QString title = window->title();
            if (!expected.isEmpty() && title != expected && title != QStringLiteral("Quick Access Panel"))
                continue;
            qWarning("panel: title='%s' visible=%d pos=(%d,%d)", qPrintable(title), int(window->isVisible()), window->x(), window->y());
            if (!window->isVisible()) {
                // QML hides the panel again when the app is not the foreground app
                // (common on classroom PCs); re-show it here after activation.
                window->setVisible(true);
            }
            const auto hwnd = reinterpret_cast<HWND>(static_cast<quintptr>(window->winId()));
            // Force the panel above everything (classroom touch PCs often run fullscreen apps).
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                         SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            SwitchToThisWindow(hwnd, TRUE);
            SetForegroundWindow(hwnd);
            break;
        }
    });
}

// ------------------------------------------------------- Cw2MaskController

namespace {

// Collect delegate rects that expose a widgetIndex property (original update_mask).
void collectWidgetRects(QQuickItem* item, QRegion& region, bool& found)
{
    const auto children = item->childItems();
    for (QQuickItem* child : children) {
        if (!child)
            continue;
        if (child->property("widgetIndex").isValid()) {
            if (child->width() <= 0 || child->height() <= 0 || !child->isVisible())
                continue;
            const QPointF scenePos = child->mapToScene(QPointF(0.0, 0.0));
            region = region.united(QRegion(QRect(static_cast<int>(scenePos.x()),
                                                 static_cast<int>(scenePos.y()),
                                                 static_cast<int>(child->width()),
                                                 static_cast<int>(child->height()))));
            found = true;
        } else {
            collectWidgetRects(child, region, found);
        }
    }
}
} // namespace

Cw2MaskController::Cw2MaskController(QObject* parent)
    : QObject(parent)
{
    m_timer.setInterval(33);
    connect(&m_timer, &QTimer::timeout, this, &Cw2MaskController::tick);
    m_timer.start();
}

void Cw2MaskController::requestUpdate()
{
    tick();
}

void Cw2MaskController::tick()
{
    if (m_window.isNull())
        findWindow();
    if (m_window.isNull())
        return;
    updateMask();
    updateHover();
}

void Cw2MaskController::findWindow()
{
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow* window : windows) {
        auto* quickWindow = qobject_cast<QQuickWindow*>(window);
        if (!quickWindow || !quickWindow->isVisible())
            continue;
        // Main window is Qt.Tool + frameless; settings and other windows are normal windows.
        if (quickWindow->type() != Qt::Tool
            && !(quickWindow->flags() & Qt::FramelessWindowHint))
            continue;
        if (!quickWindow->findChild<QObject*>("widgetsLoader"))
            continue;
        m_window = quickWindow;
        m_region = QRegion();
        return;
    }
}

void Cw2MaskController::applyRegion(const QRegion& region)
{
    if (!m_window.isNull() && region == m_region)
        return;
    m_region = region;
    if (m_window.isNull())
        return;
    m_window->setMask(region);
}

void Cw2MaskController::updateMask()
{
    QObject* loader = m_window->findChild<QObject*>("widgetsLoader");
    if (!loader) {
        applyRegion(QRegion(QRect(0, 0, 1, 1)));
        return;
    }

    const bool editMode = loader->property("editMode").toBool();
    const bool menuVisible = loader->property("menuVisible").toBool();
    if (editMode || menuVisible) {
        // Edit mode / open menu needs the whole window to accept input.
        applyRegion(QRegion());
        return;
    }

    QRegion mask;
    auto* flow = qobject_cast<QQuickItem*>(m_window->findChild<QObject*>("widgetsFlow"));
    if (flow) {
        bool found = false;
        collectWidgetRects(flow, mask, found);
        if (!found && flow->width() > 0 && flow->height() > 0) {
            const QPointF scenePos = flow->mapToScene(QPointF(0.0, 0.0));
            mask = mask.united(QRegion(QRect(static_cast<int>(scenePos.x()),
                                             static_cast<int>(scenePos.y()),
                                             static_cast<int>(flow->width()),
                                             static_cast<int>(flow->height()))));
        }
    }

    auto* floating = qobject_cast<QQuickItem*>(m_window->findChild<QObject*>("floatingWidgetContainer"));
    if (floating && floating->isVisible()) {
        qreal scale = floating->property("scale").toReal();
        if (scale <= 0)
            scale = 1.0;
        const int fw = static_cast<int>(floating->width() * scale);
        const int fh = static_cast<int>(floating->height() * scale);
        if (fw > 0 && fh > 0) {
            mask = mask.united(QRegion(QRect(static_cast<int>(floating->x()),
                                             static_cast<int>(floating->y()), fw, fh)));
        }
    }

    if (mask.isEmpty()) {
        // An empty mask would make the full-screen window cover the desktop; keep a minimal region.
        mask = QRegion(QRect(0, 0, 1, 1));
    }
    applyRegion(mask);
}

void Cw2MaskController::updateHover()
{
    const quint64 revision = core_config_revision();
    if (revision != m_configRevision) {
        m_configRevision = revision;
        m_hoverFade = configValue(QStringLiteral("interactions.hover_fade")).toBool();
    }
    if (!m_hoverFade || m_region.isEmpty())
        return;

    const QPoint local = m_window->mapFromGlobal(QCursor::pos());
    const bool inRegion = m_region.contains(local);
    if (inRegion == m_acceptsInput)
        return;
    m_acceptsInput = inRegion;
    m_window->setProperty("mouseHovered", inRegion);
}

// ------------------------------------------------------------ Cw2Backend

Cw2Backend::Cw2Backend(QObject* parent)
    : QObject(parent)
{
    m_configs = new Cw2Configs(this);
    m_widgetsBackend = new Cw2WidgetsBackend(this);
    m_widgetsModel = new Cw2WidgetsModel(m_widgetsBackend, this);
    m_appCentral = new Cw2AppCentral(this);
    m_themeManager = new Cw2ThemeManager(this);
    m_pathManager = new Cw2PathManager(this);
    m_windowManager = new Cw2WindowManager(this);
    m_utilsBackend = new Cw2UtilsBackend(m_appCentral);
    m_pluginManager = new Cw2PluginManager(this);
    g_appCentral = m_appCentral;
    m_maskController = new Cw2MaskController(this);
}

std::unique_ptr<Cw2Backend> cw2_backend_new()
{
    return std::unique_ptr<Cw2Backend>(new Cw2Backend());
}

void cw2_emit_toggle_panel()
{
    if (g_appCentral)
        g_appCentral->emitTogglePanelAtCursor();
}

void cw2_schedule_open_panel(int delayMs)
{
    QTimer::singleShot(delayMs, []() { cw2_emit_toggle_panel(); });
}


void cw2_grab_windows(int delayMs)
{
    const QString target = qEnvironmentVariable("CW2_GRAB_DIR");
    if (target.isEmpty())
        return;
    QTimer::singleShot(delayMs, [target]() {
        QDir().mkpath(target);
        int index = 0;
        for (QWindow* window : QGuiApplication::topLevelWindows()) {
            auto* quick = qobject_cast<QQuickWindow*>(window);
            if (!quick || !quick->isVisible())
                continue;
            const QImage image = quick->grabWindow();
            if (image.isNull())
                continue;
            const QString path = QStringLiteral("%1/window-%2.png").arg(target).arg(index++);
            image.save(path);
            qWarning("grabbed %s (%dx%d) -> %s", qPrintable(quick->title()), image.width(),
                     image.height(), qPrintable(path));
        }
    });
}

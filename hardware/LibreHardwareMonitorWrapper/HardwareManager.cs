using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using LibreHardwareMonitorWrapper.Lhm;

namespace LibreHardwareMonitorWrapper;

public class HardwareManager
{
    private const int NbSearch = 24;
    private static readonly TimeSpan SearchDelay = TimeSpan.FromSeconds(5);

    private volatile List<BaseHardware> _hardwareList;
    private volatile bool _hasNewHardware;

    private readonly HardwareResearcher _hardwareResearcher = new();


    public HardwareManager()
    {
        _hardwareResearcher.Start();
        _hardwareList = _hardwareResearcher.GetHardwareList();
        LogHardwareList();
    }

    private void LogHardwareList()
    {
        var nbControl = _hardwareList.Count(h => h.Type == HardwareType.Control);
        var nbFan = _hardwareList.Count(h => h.Type == HardwareType.Fan);
        var nbTemp = _hardwareList.Count(h => h.Type == HardwareType.Temp);
        Logger.Info("Control: " + nbControl + ", Fans: " + nbFan + ", Temps: " + nbTemp);

        foreach (var h in _hardwareList)
        {
            Logger.Debug(h.Type + ": " + h.Name);
        }
    }

    public void Update()
    {
        _hardwareResearcher.Update();
    }

    // Lhm can miss some hardware at startup, when another program is using it
    public async Task SearchMissingHardware(CancellationToken token)
    {
        for (var i = 0; i < NbSearch; i++)
        {
            await Task.Delay(SearchDelay, token);

            if (!_hardwareResearcher.IsMotherboardChipFound()) _hardwareResearcher.ReloadMotherboard();

            AddNewHardware();
        }
    }

    // The index of the hardware already in the list doesn't change, because the client uses it
    private void AddNewHardware()
    {
        var hardwareList = new List<BaseHardware>(_hardwareList);

        foreach (var hardware in _hardwareResearcher.GetHardwareList())
        {
            if (hardwareList.Any(h => h.Id == hardware.Id)) continue;

            hardware.Index = hardwareList.Count;
            hardwareList.Add(hardware);
            Logger.Info("New hardware found: " + hardware.Id);
        }

        if (hardwareList.Count == _hardwareList.Count) return;

        _hardwareList = hardwareList;
        _hasNewHardware = true;
    }

    public bool HasNewHardware()
    {
        if (!_hasNewHardware) return false;

        _hasNewHardware = false;
        return true;
    }

    public int GetValue(int index)
    {
        var hardware = _hardwareList[index];
        return hardware.Type switch
        {
            HardwareType.Control => (hardware as Control)!.Value(),
            HardwareType.Fan => (hardware as Sensor)!.Value(),
            HardwareType.Temp => (hardware as Sensor)!.Value(),
            _ => throw new ArgumentOutOfRangeException(nameof(hardware.Type), hardware.Type, "Unknown hardware type")
        };
    }

    public void SetValue(int index, int value)
    {
        var control = _hardwareList[index] as Control;
        control!.SetSpeed(value);
    }

    public void SetAuto(int index)
    {
        var control = _hardwareList[index] as Control;
        control!.SetAuto();
    }

    public void Stop()
    {
        SetAllAuto();
        _hardwareResearcher.Stop();
    }

    public string HardwareListToJson()
    {
        var serializerOptions = new JsonSerializerOptions
        {
            Converters =
            {
                new JsonStringEnumConverter()
            }
        };
        var jsonText = JsonSerializer.Serialize(_hardwareList, serializerOptions);

        var stringBuilder = new StringBuilder(jsonText);
        stringBuilder.Append('\n');
        return stringBuilder.ToString();
    }

    private void SetAllAuto()
    {
        foreach (var control in _hardwareList)
        {
            (control as Control)?.SetAuto();
        }
    }
}
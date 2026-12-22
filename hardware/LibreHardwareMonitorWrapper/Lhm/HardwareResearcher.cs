using LibreHardwareMonitor.Hardware;

namespace LibreHardwareMonitorWrapper.Lhm;

public class HardwareResearcher : IVisitor
{
    private readonly Computer _mComputer = new()
    {
        IsBatteryEnabled = true,
        IsControllerEnabled = true,
        IsCpuEnabled = true,
        IsGpuEnabled = true,
        IsMemoryEnabled = true,
        IsMotherboardEnabled = true,
        IsNetworkEnabled = true,
        IsPsuEnabled = true,
        IsStorageEnabled = true
    };

    private bool _isStarted;

    /////////////////////////// Visitor ///////////////////////////
    public void VisitComputer(IComputer computer)
    {
        computer.Traverse(this);
    }

    public void VisitHardware(IHardware hardware)
    {
        hardware.Update();
        foreach (var subHardware in hardware.SubHardware)
            subHardware.Accept(this);
    }

    public void VisitSensor(ISensor sensor)
    {
    }

    public void VisitParameter(IParameter parameter)
    {
    }

    public void Start()
    {
        if (_isStarted)
            return;

        var isChipBusy = ChipLock.IsBusy();
        _mComputer.Open();
        LogMotherboardSearch(isChipBusy);
        _mComputer.Accept(this);

        _isStarted = true;
    }

    public void Stop()
    {
        Logger.Info("Shutdown lhm");

        if (!_isStarted)
            return;

        _mComputer.Close();
        _isStarted = false;
    }


    public List<BaseHardware> GetHardwareList()
    {
        if (!_isStarted)
            throw new Exception();

        var nbControl = 0;
        var nbFan = 0;
        var nbTemp = 0;
        var nbTot = 0;
        var hardwareList = new List<BaseHardware>();

        void AddHardware(ISensor sensor)
        {
            if (sensor.SensorType != SensorType.Control && sensor.SensorType != SensorType.Temperature &&
                sensor.SensorType != SensorType.Fan)
                return;

            var id = sensor.Identifier.ToString();
            var name = sensor.Name.Length > 0 ? sensor.Name : sensor.SensorType.ToString();
            switch (sensor.SensorType)
            {
                case SensorType.Control:
                    id ??= SensorType.Control.ToString() + nbControl;
                    hardwareList.Add(new Control(id, name, name, sensor, nbTot));
                    nbControl += 1;
                    break;
                case SensorType.Fan:
                    id ??= SensorType.Fan.ToString() + nbFan;
                    hardwareList.Add(new Sensor(id, name, name, sensor, nbTot, HardwareType.Fan));
                    nbFan += 1;
                    break;
                case SensorType.Temperature:
                    id ??= SensorType.Temperature.ToString() + nbTemp;
                    hardwareList.Add(new Sensor(id, name, name, sensor, nbTot, HardwareType.Temp));
                    nbTemp += 1;
                    break;

                default: throw new Exception("wrong sensor type");
            }

            nbTot += 1;
        }

        var hardwareArray = _mComputer.Hardware;
        foreach (var hardware in hardwareArray)
        {
            var sensorArray = hardware.Sensors;
            foreach (var sensor in sensorArray) AddHardware(sensor);

            var subHardwareArray = hardware.SubHardware;
            foreach (var subHardware in subHardwareArray)
            {
                var subSensorArray = subHardware.Sensors;
                foreach (var subSensor in subSensorArray) AddHardware(subSensor);
            }
        }

        Logger.Info("Control: " + nbControl + ", Fans: " + nbFan + ", Temps: " + nbTemp);

        foreach (var h in hardwareList)
        {
            Logger.Debug(h.Type + ": " + h.Name);
        }
        return hardwareList;
    }

    public void Update()
    {
        _mComputer.Accept(this);
    }

    public bool IsMotherboardChipFound()
    {
        return _mComputer.Hardware.Any(hardware =>
            hardware.HardwareType == LibreHardwareMonitor.Hardware.HardwareType.Motherboard &&
            hardware.SubHardware.Length > 0);
    }

    private void LogMotherboardSearch(bool isChipBusy)
    {
        var isFound = IsMotherboardChipFound();
        Logger.Info("Motherboard chip found: " + isFound + ", busy before: " + isChipBusy + ", busy after: " + ChipLock.IsBusy());

        if (isFound) return;

        // the chips which answered with an unknown id
        var unknownChips = _mComputer.Hardware
            .Where(hardware => hardware.HardwareType == LibreHardwareMonitor.Hardware.HardwareType.Motherboard)
            .SelectMany(hardware => hardware.GetReport().Split('\n'))
            .Where(line => line.StartsWith("Chip ID"))
            .Select(line => line.Trim());
        Logger.Info("Unknown chips: [" + string.Join(", ", unknownChips) + "]");
    }

    // lhm only searches the chips of the motherboard when it is enabled
    public void ReloadMotherboard()
    {
        _mComputer.IsMotherboardEnabled = false;
        var isChipBusy = ChipLock.IsBusy();
        _mComputer.IsMotherboardEnabled = true;
        LogMotherboardSearch(isChipBusy);
        Update();
    }
}
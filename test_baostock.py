import baostock as bs
import pandas as pd

print("登录 Baostock...")
lg = bs.login()
print(f"登录结果: error_code={lg.error_code}, error_msg={lg.error_msg}")

print("\n测试股票代码 sz.300059 (东方财富)...")
rs = bs.query_history_k_data_plus(
    "sz.300059",
    "date,time,code,open,high,low,close,volume,amount",
    start_date='2024-01-01',
    end_date='2024-01-31',
    frequency="d",
    adjustflag="3"
)

if rs.error_code == '0':
    data_list = []
    while (rs.error_code == '0') & rs.next():
        data_list.append(rs.get_row_data())
    
    if len(data_list) > 0:
        print(f"成功获取 {len(data_list)} 条日线数据")
        fields = rs.fields if isinstance(rs.fields, str) else ','.join(rs.fields) if isinstance(rs.fields, list) else "date,time,code,open,high,low,close,volume,amount"
        columns = fields.split(',')
        df = pd.DataFrame(data_list, columns=columns)
        print(f"前5条数据:\n{df.head()}")
    else:
        print(f"查询成功但无数据")
else:
    print(f"查询失败: {rs.error_msg}")

print("\n\n测试ETF代码 sh.511380 (可转债ETF)...")
rs = bs.query_history_k_data_plus(
    "sh.511380",
    "date,code,open,high,low,close,volume,amount",
    start_date='2024-01-01',
    end_date='2024-01-31',
    frequency="d",
    adjustflag="3"
)

if rs.error_code == '0':
    data_list = []
    while (rs.error_code == '0') & rs.next():
        data_list.append(rs.get_row_data())
    
    if len(data_list) > 0:
        print(f"成功获取 {len(data_list)} 条ETF数据")
        fields = rs.fields if isinstance(rs.fields, str) else ','.join(rs.fields) if isinstance(rs.fields, list) else "date,code,open,high,low,close,volume,amount"
        columns = fields.split(',')
        df = pd.DataFrame(data_list, columns=columns)
        print(f"前5条数据:\n{df.head()}")
    else:
        print(f"查询成功但无数据")
else:
    print(f"查询失败: {rs.error_msg}")

print("\n\n测试分钟线数据 sz.300059...")
rs = bs.query_history_k_data_plus(
    "sz.300059",
    "date,time,code,open,high,low,close,volume,amount",
    start_date='2024-01-02',
    end_date='2024-01-05',
    frequency="5",
    adjustflag="3"
)

if rs.error_code == '0':
    data_list = []
    while (rs.error_code == '0') & rs.next():
        data_list.append(rs.get_row_data())
    
    if len(data_list) > 0:
        print(f"成功获取 {len(data_list)} 条5分钟数据")
        fields = rs.fields if isinstance(rs.fields, str) else ','.join(rs.fields) if isinstance(rs.fields, list) else "date,time,code,open,high,low,close,volume,amount"
        columns = fields.split(',')
        df = pd.DataFrame(data_list, columns=columns)
        print(f"前5条数据:\n{df.head()}")
        print(f"时间格式示例: {df['time'].iloc[0] if 'time' in df.columns else 'N/A'}")
    else:
        print(f"查询成功但无数据")
else:
    print(f"查询失败: {rs.error_msg}")

print("\n\n测试所有周期...")
intervals = [
    ('5', '5分钟'),
    ('15', '15分钟'),
    ('30', '30分钟'),
    ('60', '60分钟'),
    ('d', '日线'),
    ('w', '周线'),
    ('m', '月线'),
]

for freq, name in intervals:
    rs = bs.query_history_k_data_plus(
        "sz.300059",
        "date,time,code,open,high,low,close,volume,amount" if freq != 'd' and freq != 'w' and freq != 'm' else "date,code,open,high,low,close,volume,amount",
        start_date='2024-01-01',
        end_date='2024-01-31',
        frequency=freq,
        adjustflag="3"
    )
    
    if rs.error_code == '0':
        data_list = []
        while (rs.error_code == '0') & rs.next():
            data_list.append(rs.get_row_data())
        print(f"{name}: 获取到 {len(data_list)} 条数据")
    else:
        print(f"{name}: 查询失败 - {rs.error_msg}")

bs.logout()
print("\n已登出")
